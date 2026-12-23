//! Managed roots live across each call or allocation. Every value has a stack home.
use super::{Root, contains_references, escape};
use crate::mir_backend::{Diagnostic, Span, frame::Frame, layout, mir};
use mir::{
    Callee, Function, InstructionKind as I, LocalId, Place, PlaceBase, TerminatorKind as T, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::mir_backend) fn promoted(
    types: &mir::TypeTable,
    f: &Function,
    known: &escape::NoEscape,
    package_initializer: bool,
) -> BTreeSet<LocalId> {
    let instructions = f.blocks.iter().flat_map(|block| &block.instructions);
    let mut escaping = BTreeSet::new();
    let mut addresses = Vec::new();
    for instruction in instructions.clone() {
        if let I::AddressOf(Place {
            base: PlaceBase::Local(local),
            ..
        }) = instruction.kind
        {
            addresses.push((local, instruction.results[0]));
        }
        escaping.extend(escape::escaping_operands(&instruction.kind, known));
    }
    escaping.extend(
        f.blocks
            .iter()
            .flat_map(|block| escape::escaping_terminator(&block.terminator.kind)),
    );
    addresses
        .into_iter()
        .filter_map(|(local, reference)| {
            // A package initializer's literal address allocates even when discarded.
            (package_initializer
                || escaping.contains(&reference)
                || contains_references(types, f.locals[local.0 as usize].ty))
            .then_some(local)
        })
        .collect()
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Storage {
    Value(ValueId),
    Local(LocalId, u32),
}

type Live = BTreeSet<Storage>;

pub(in crate::mir_backend) struct Liveness {
    sites: BTreeMap<mir::InstructionId, Vec<Root>>,
    pub local_slots: BTreeSet<u32>,
}

impl Liveness {
    pub fn new(types: &mir::TypeTable, f: &Function, frame: &Frame) -> Result<Self, Diagnostic> {
        let accesses = Accesses::new(types, f, frame)?;
        let mut entry = vec![Live::new(); f.blocks.len()];
        loop {
            let mut changed = false;
            for block in f.blocks.iter().rev() {
                let mut live = through_terminator(f, &entry, &block.terminator.kind);
                for instruction in block.instructions.iter().rev() {
                    accesses.transfer(&mut live, instruction);
                    accesses.add_operands(&mut live, instruction);
                }
                let before = &mut entry[block.id.0 as usize];
                changed |= *before != live;
                *before = live;
            }
            if !changed {
                break;
            }
        }

        let mut sites = BTreeMap::new();
        let mut local_slots = BTreeSet::new();
        for block in &f.blocks {
            let mut live = through_terminator(f, &entry, &block.terminator.kind);
            for instruction in block.instructions.iter().rev() {
                accesses.transfer(&mut live, instruction);
                // These operations reread their snapshots after their internal allocator call.
                if matches!(
                    instruction.kind,
                    I::MapWrite { value: Some(_), .. }
                        | I::SliceAppend { .. }
                        | I::StringConvert { .. }
                        | I::Here { .. }
                        | I::StringConcat { .. }
                        | I::InterfacePack {
                            by_reference: false,
                            ..
                        }
                ) {
                    accesses.add_operands(&mut live, instruction);
                }
                // The caller keeps the environment alive while the callee prepares its
                // typed capture roots, including across parameter storage allocations.
                if let I::Call {
                    callee: Callee::Indirect(value),
                    ..
                } = instruction.kind
                {
                    live.insert(Storage::Value(value));
                }
                if matches!(
                    instruction.kind,
                    I::Call {
                        callee: Callee::Direct(_) | Callee::Indirect(_),
                        ..
                    } | I::MapMake { .. }
                        | I::BufferAlloc { .. }
                        | I::MapWrite { value: Some(_), .. }
                        | I::SliceMake { .. }
                        | I::SliceAppend { .. }
                        | I::StringConvert { .. }
                        | I::Here { .. }
                        | I::StringConcat { .. }
                        | I::InterfacePack {
                            by_reference: false,
                            ..
                        }
                ) || matches!(instruction.kind, I::LocalStorageLive(id) if frame.promoted.contains(&id))
                {
                    let roots = live
                        .iter()
                        .filter_map(|storage| match *storage {
                            Storage::Value(id) => {
                                let ty = f.values[id.0 as usize].ty;
                                (!frame.initializer.inlined(id) && contains_references(types, ty))
                                    .then(|| Root {
                                        offset: frame.value(id),
                                        ty: Some(ty),
                                    })
                            }
                            Storage::Local(id, offset) => {
                                let offset = frame.local(id) + offset;
                                local_slots.insert(offset);
                                Some(Root { offset, ty: None })
                            }
                        })
                        .collect();
                    sites.insert(instruction.id, roots);
                }
                accesses.add_operands(&mut live, instruction);
            }
        }
        Ok(Self { sites, local_slots })
    }

    pub fn at(&self, instruction: mir::InstructionId) -> &[Root] {
        &self.sites[&instruction]
    }
}

fn through_terminator(f: &Function, entry: &[Live], terminator: &T) -> Live {
    let from_edge = |edge: &mir::Edge| {
        let target_live = &entry[edge.target.0 as usize];
        let mut live = target_live.clone();
        let target = &f.blocks[edge.target.0 as usize];
        for param in &target.parameters {
            live.remove(&Storage::Value(*param));
        }
        for (param, arg) in target.parameters.iter().zip(&edge.arguments) {
            if target_live.contains(&Storage::Value(*param)) {
                live.insert(Storage::Value(*arg));
            }
        }
        live
    };
    match terminator {
        T::Jump(edge) => from_edge(edge),
        T::Branch {
            condition,
            then_edge,
            else_edge,
        } => {
            let mut live = from_edge(then_edge);
            live.extend(from_edge(else_edge));
            live.insert(Storage::Value(*condition));
            live
        }
        T::Return(values) => values.iter().copied().map(Storage::Value).collect(),
        T::Trap(_) | T::Unreachable => Live::new(),
    }
}

struct Accesses {
    values: Vec<bool>,
    reads: BTreeMap<mir::InstructionId, Vec<Storage>>,
    kills: BTreeMap<mir::InstructionId, Vec<Storage>>,
}

impl Accesses {
    fn new(types: &mir::TypeTable, f: &Function, frame: &Frame) -> Result<Self, Diagnostic> {
        let mut accesses = Self {
            values: f
                .values
                .iter()
                .map(|value| contains_references(types, value.ty))
                .collect(),
            reads: BTreeMap::new(),
            kills: BTreeMap::new(),
        };
        let locals = f
            .locals
            .iter()
            .map(|local| {
                let mut offsets = Vec::new();
                if frame.promoted.contains(&local.id) {
                    offsets.push(0);
                } else {
                    root_offsets(types, local.ty, 0, local.span, &mut offsets)?;
                }
                Ok(offsets)
            })
            .collect::<Result<Vec<_>, Diagnostic>>()?;
        let constant_indices = f
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| match instruction.kind {
                I::Constant(mir::Constant::Integer { bits, .. }) => {
                    Some((instruction.results[0], u32::try_from(bits).ok()?))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();

        for instruction in f.blocks.iter().flat_map(|block| &block.instructions) {
            let id = instruction.id;
            let mut place_access = |place: &Place, write: bool| -> Result<(), Diagnostic> {
                let PlaceBase::Local(local) = place.base else {
                    return Ok(());
                };
                let offsets = &locals[local.0 as usize];
                if offsets.is_empty() {
                    return Ok(());
                }
                if frame.promoted.contains(&local) {
                    accesses
                        .reads
                        .entry(id)
                        .or_default()
                        .push(Storage::Local(local, 0));
                    return Ok(());
                }
                let local_ty = f.locals[local.0 as usize].ty;
                let range =
                    static_region(types, local_ty, place, &constant_indices, instruction.span)?;
                let indirect = place
                    .projections
                    .iter()
                    .any(|part| matches!(part, mir::Projection::Dereference));
                let target = if !write || indirect {
                    &mut accesses.reads
                } else if range.is_some() {
                    &mut accesses.kills
                } else {
                    // An unknown subscript may change any one element.
                    return Ok(());
                };
                target.entry(id).or_default().extend(
                    offsets
                        .iter()
                        .copied()
                        .filter(|offset| range.as_ref().is_none_or(|range| range.contains(offset)))
                        .map(|offset| Storage::Local(local, offset)),
                );
                Ok(())
            };
            match &instruction.kind {
                I::AddressOf(place) | I::Load { place, .. } => place_access(place, false)?,
                I::Store { place, .. } => place_access(place, true)?,
                I::AggregateCopy {
                    source,
                    destination,
                    ..
                } => {
                    place_access(source, false)?;
                    place_access(destination, true)?;
                }
                I::LocalStorageLive(local) => {
                    accesses.kills.entry(id).or_default().extend(
                        locals[local.0 as usize]
                            .iter()
                            .map(|&offset| Storage::Local(*local, offset)),
                    );
                }
                _ => {}
            }
        }
        Ok(accesses)
    }

    fn transfer(&self, live: &mut Live, instruction: &mir::Instruction) {
        for result in &instruction.results {
            live.remove(&Storage::Value(*result));
        }
        for killed in self.kills.get(&instruction.id).into_iter().flatten() {
            live.remove(killed);
        }
        live.extend(self.reads.get(&instruction.id).into_iter().flatten());
    }

    fn add_operands(&self, live: &mut Live, instruction: &mir::Instruction) {
        live.extend(
            instruction
                .kind
                .operands()
                .into_iter()
                .filter(|id| self.values[id.0 as usize])
                .map(Storage::Value),
        );
    }
}

fn static_region(
    types: &mir::TypeTable,
    mut ty: mir::TypeId,
    place: &Place,
    indices: &BTreeMap<ValueId, u32>,
    span: Span,
) -> Result<Option<std::ops::Range<u32>>, Diagnostic> {
    let mut offset = 0;
    for projection in &place.projections {
        match *projection {
            mir::Projection::Field { index, ty: field } => {
                offset += layout::data(types, ty, span)?.fields[index as usize];
                ty = field;
            }
            mir::Projection::Index { index, element } => {
                let Some(index) = indices.get(&index) else {
                    return Ok(None);
                };
                let Some(mir::TypeKind::Array { length, .. }) = types.underlying_kind(ty) else {
                    unreachable!("validated array place");
                };
                if index >= length {
                    return Ok(Some(0..0));
                }
                offset += index * layout::data(types, element, span)?.size;
                ty = element;
            }
            mir::Projection::Dereference => return Ok(Some(offset..offset + 4)),
            mir::Projection::Offset { .. } => unreachable!("raw offsets require a pointer base"),
        }
    }
    Ok(Some(offset..offset + layout::data(types, ty, span)?.size))
}

fn root_offsets(
    types: &mir::TypeTable,
    ty: mir::TypeId,
    base: u32,
    span: Span,
    offsets: &mut Vec<u32>,
) -> Result<(), Diagnostic> {
    if !contains_references(types, ty) {
        return Ok(());
    }
    match types.underlying_kind(ty) {
        Some(
            mir::TypeKind::Pointer(_)
            | mir::TypeKind::String
            | mir::TypeKind::Slice(_)
            | mir::TypeKind::Map { .. }
            | mir::TypeKind::Buffer
            | mir::TypeKind::Interface(_),
        ) => offsets.push(base),
        Some(mir::TypeKind::Function(_)) => offsets.push(base + 4),
        Some(mir::TypeKind::Array { length, element }) => {
            let stride = layout::data(types, *element, span)?.size;
            for i in 0..*length {
                root_offsets(types, *element, base + i * stride, span, offsets)?;
            }
        }
        Some(mir::TypeKind::Struct(structure)) => {
            for (field, offset) in structure
                .fields
                .iter()
                .zip(layout::data(types, ty, span)?.fields)
            {
                root_offsets(types, field.ty, base + offset, span, offsets)?;
            }
        }
        _ => unreachable!("reference-bearing local"),
    }
    Ok(())
}
