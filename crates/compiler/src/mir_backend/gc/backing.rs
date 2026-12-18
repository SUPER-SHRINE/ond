//! Flow-insensitive origins for slice descriptors and string byte views.
use super::{contains_references, escape::NoEscape};
use crate::mir_backend::mir;
use mir::{
    BasicBlock, Callee, Function, InstructionId, InstructionKind as I, LocalId, Place, PlaceBase,
    TerminatorKind as T, TypeId, TypeKind, TypeTable,
};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Parameter(u32),
    Allocation(InstructionId),
    Unknown,
}

pub(in crate::mir_backend) fn is_view(types: &TypeTable, ty: TypeId) -> bool {
    matches!(
        types.underlying_kind(ty),
        Some(TypeKind::Slice(_) | TypeKind::String)
    )
}

pub(super) fn pointer_free(types: &TypeTable, ty: TypeId) -> bool {
    match types.underlying_kind(ty) {
        Some(TypeKind::Slice(element)) => !contains_references(types, *element),
        Some(TypeKind::String) => true,
        _ => false,
    }
}

pub(in crate::mir_backend) struct Plan {
    pub temporary: BTreeSet<InstructionId>,
    pub borrowed: Vec<u32>,
    origins: Vec<BTreeSet<Origin>>,
}

impl Plan {
    pub fn new(types: &TypeTable, f: &Function, known: &NoEscape) -> Self {
        if !f.values.iter().any(|v| is_view(types, v.ty))
            && !f.locals.iter().any(|l| is_view(types, l.ty))
        {
            return Self {
                temporary: BTreeSet::new(),
                borrowed: Vec::new(),
                origins: Vec::new(),
            };
        }
        let mut graph = Flow::new(f.values.len() + f.locals.len());
        let mut eligible = BTreeSet::new();
        // Keep wholly unused results collectible. Their allocation still runs
        // because bounds and allocation failure can trap.
        let used = f
            .blocks
            .iter()
            .flat_map(|block| {
                let arguments = successors(block)
                    .into_iter()
                    .flatten()
                    .flat_map(|edge| &edge.arguments);
                let returned = match &block.terminator.kind {
                    T::Return(values) => values.as_slice(),
                    _ => &[],
                };
                block
                    .instructions
                    .iter()
                    .flat_map(|i| i.kind.operands())
                    .chain(arguments.chain(returned).copied())
            })
            .collect::<BTreeSet<_>>();
        let local = |id: LocalId| f.values.len() + id.0 as usize;
        let addressed = f
            .blocks
            .iter()
            .flat_map(|b| &b.instructions)
            .filter_map(|i| match &i.kind {
                I::AddressOf(Place {
                    base: PlaceBase::Local(id),
                    ..
                }) => Some(*id),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        let private = |id: LocalId| {
            let l = &f.locals[id.0 as usize];
            !l.address_taken && !addressed.contains(&id) && is_view(types, l.ty)
        };
        let private_place = |place: &Place| match place.base {
            PlaceBase::Local(id) if place.projections.is_empty() && private(id) => Some(local(id)),
            _ => None,
        };
        for (n, id) in f.parameters.iter().copied().enumerate() {
            let ty = f.locals[id.0 as usize].ty;
            if is_view(types, ty) {
                let origin = if private(id) && pointer_free(types, ty) {
                    Origin::Parameter(n as u32)
                } else {
                    Origin::Unknown
                };
                graph.seed(local(id), origin);
            }
        }
        for block in &f.blocks {
            let mut repeats = None;
            for i in &block.instructions {
                let mut results = i
                    .results
                    .iter()
                    .copied()
                    .filter(|v| is_view(types, f.values[v.0 as usize].ty));
                let result = results.next().map(|v| v.0 as usize);
                match &i.kind {
                    I::SliceMake { .. }
                    | I::SliceAppend { .. }
                    | I::Here { .. }
                    | I::StringConcat { .. }
                    | I::StringConvert { .. } => {
                        let result = result.expect("validated view allocation");
                        graph.seed(result, Origin::Allocation(i.id));
                        if !matches!(i.kind, I::StringConvert { .. })
                            && pointer_free(types, f.values[result].ty)
                            && used.contains(&f.values[result].id)
                            && !*repeats.get_or_insert_with(|| can_repeat(f, block))
                        {
                            eligible.insert(i.id);
                        }
                        if let I::SliceAppend {
                            slice,
                            values,
                            spread,
                        } = &i.kind
                        {
                            graph.copy(slice.0 as usize, result);
                            if !spread {
                                for value in values {
                                    graph.escape(value.0 as usize);
                                }
                            }
                        }
                    }
                    I::SliceRange { slice, .. } => {
                        graph.copy(slice.0 as usize, result.expect("validated slice range"));
                    }
                    I::Cast { value, .. }
                        if result.is_some_and(|r| {
                            types.underlying_kind(f.values[r].ty)
                                == types.underlying_kind(f.values[value.0 as usize].ty)
                        }) =>
                    {
                        graph.copy(value.0 as usize, result.expect("validated view cast"));
                    }
                    I::Load { place, .. } => {
                        if let Some(result) = result {
                            if let Some(source) = private_place(place) {
                                graph.copy(source, result);
                            } else {
                                graph.seed(result, Origin::Unknown);
                            }
                        }
                    }
                    I::Store { place, value, .. } => {
                        if let Some(destination) = private_place(place) {
                            graph.copy(value.0 as usize, destination);
                        } else {
                            graph.escape(value.0 as usize);
                            if let PlaceBase::Local(id) = place.base
                                && is_view(types, f.locals[id.0 as usize].ty)
                            {
                                graph.seed(local(id), Origin::Unknown);
                            }
                        }
                    }
                    I::AggregateCopy {
                        source,
                        destination,
                        ..
                    } => match (private_place(source), private_place(destination)) {
                        (Some(src), Some(dst)) => graph.copy(src, dst),
                        (Some(src), None) => graph.escape(src),
                        (None, Some(dst)) => graph.seed(dst, Origin::Unknown),
                        (None, None) => {}
                    },
                    I::Call {
                        callee: Callee::Direct(callee),
                        arguments,
                        ..
                    } => {
                        for (n, value) in arguments.iter().enumerate() {
                            if !known
                                .get(callee)
                                .is_some_and(|indices| indices.contains(&(n as u32)))
                            {
                                graph.escape(value.0 as usize);
                            }
                        }
                        for result in result.into_iter().chain(results.map(|v| v.0 as usize)) {
                            graph.seed(result, Origin::Unknown);
                        }
                    }
                    I::Constant(mir::Constant::Zero(_) | mir::Constant::Nil(_))
                    | I::Check(_)
                    | I::SliceMeasure { .. }
                    | I::StringIndex { .. }
                    | I::StringEqual { .. } => {}
                    _ => {
                        for value in i.kind.operands() {
                            graph.escape(value.0 as usize);
                        }
                        for result in result.into_iter().chain(results.map(|v| v.0 as usize)) {
                            graph.seed(result, Origin::Unknown);
                        }
                    }
                }
            }
            if let T::Return(values) = &block.terminator.kind {
                for value in values {
                    graph.escape(value.0 as usize);
                }
            }
            for edge in successors(block).into_iter().flatten() {
                for (arg, param) in edge
                    .arguments
                    .iter()
                    .zip(&f.blocks[edge.target.0 as usize].parameters)
                {
                    graph.copy(arg.0 as usize, param.0 as usize);
                }
            }
        }
        let (origins, escaped) = graph.solve();
        eligible.retain(|id| !escaped.contains(&Origin::Allocation(*id)));
        let borrowed = f
            .parameters
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(n, id)| {
                (origins[local(id)].contains(&Origin::Parameter(n as u32))
                    && !escaped.contains(&Origin::Parameter(n as u32)))
                .then_some(n as u32)
            })
            .collect();
        Self {
            temporary: eligible,
            borrowed,
            origins: origins.into_iter().skip(f.values.len()).collect(),
        }
    }

    pub fn placement(&self, id: LocalId) -> super::super::BackingPlacement {
        use super::super::BackingPlacement;
        let mut placements = self.origins[id.0 as usize]
            .iter()
            .map(|origin| match origin {
                Origin::Allocation(id) if self.temporary.contains(id) => {
                    BackingPlacement::Temporary
                }
                Origin::Allocation(_) => BackingPlacement::GcHeap,
                _ => BackingPlacement::Unknown,
            });
        let Some(first) = placements.next() else {
            return BackingPlacement::Unknown;
        };
        if placements.all(|p| p == first) {
            first
        } else {
            BackingPlacement::Unknown
        }
    }
}

struct Flow {
    copies: Vec<Vec<usize>>,
    sinks: BTreeSet<usize>,
    seeds: VecDeque<(usize, Origin)>,
}

impl Flow {
    fn new(nodes: usize) -> Self {
        Self {
            copies: vec![Vec::new(); nodes],
            sinks: BTreeSet::new(),
            seeds: VecDeque::new(),
        }
    }

    fn copy(&mut self, source: usize, destination: usize) {
        self.copies[source].push(destination);
    }

    fn escape(&mut self, node: usize) {
        self.sinks.insert(node);
    }

    fn seed(&mut self, node: usize, origin: Origin) {
        self.seeds.push_back((node, origin));
    }

    fn solve(mut self) -> (Vec<BTreeSet<Origin>>, BTreeSet<Origin>) {
        let mut origins = vec![BTreeSet::new(); self.copies.len()];
        let mut escaped = BTreeSet::new();
        while let Some((node, origin)) = self.seeds.pop_front() {
            if !origins[node].insert(origin) {
                continue;
            }
            if self.sinks.contains(&node) {
                escaped.insert(origin);
            }
            self.seeds
                .extend(self.copies[node].iter().map(|target| (*target, origin)));
        }
        (origins, escaped)
    }
}

fn successors(block: &BasicBlock) -> [Option<&mir::Edge>; 2] {
    match &block.terminator.kind {
        T::Jump(edge) => [Some(edge), None],
        T::Branch {
            then_edge,
            else_edge,
            ..
        } => [Some(then_edge), Some(else_edge)],
        _ => [None, None],
    }
}

fn can_repeat(f: &Function, block: &BasicBlock) -> bool {
    let mut visited = BTreeSet::new();
    let mut pending = successors(block).into_iter().flatten().collect::<Vec<_>>();
    while let Some(edge) = pending.pop() {
        if edge.target == block.id {
            return true;
        }
        if visited.insert(edge.target) {
            pending.extend(
                successors(&f.blocks[edge.target.0 as usize])
                    .into_iter()
                    .flatten(),
            );
        }
    }
    false
}
