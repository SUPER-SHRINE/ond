//! Forward private aggregate snapshots through an unobservable staging local.
use super::{layout, mir};
use mir::{AccessKind, InstructionKind as I, Place, PlaceBase, Projection, TerminatorKind as T};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Plan {
    pub eliminated_locals: BTreeSet<mir::LocalId>,
    pub eliminated_instructions: BTreeSet<mir::InstructionId>,
    pub copies: BTreeMap<mir::InstructionId, mir::ValueId>,
    pub direct_loads: BTreeMap<mir::ValueId, mir::LocalId>,
}

impl Plan {
    pub fn new(project: &mir::Project, f: &mir::Function, abi: &layout::AbiPlan) -> Self {
        let types = &project.types;
        let mut plan = Self::default();
        let is_array = |ty| matches!(types.underlying_kind(ty), Some(mir::TypeKind::Array { .. }));
        if !f
            .locals
            .iter()
            .any(|l| l.kind == mir::LocalKind::Temporary && layout::aggregate(types, l.ty))
        {
            return plan;
        }

        let mut references = vec![0usize; f.locals.len()];
        let mut has_readonly_loads = false;
        let mut private_copies = true;
        if !private_places_where(types, f, abi, |base, is_load| match *base {
            PlaceBase::Local(id) => {
                references[id.0 as usize] += 1;
                true
            }
            PlaceBase::Static { ref symbol, .. } => {
                let readonly_load = is_load && is_readonly_static(project, symbol);
                has_readonly_loads |= readonly_load;
                private_copies &= readonly_load;
                true
            }
            _ => false,
        }) {
            return plan;
        }
        let uses = has_readonly_loads.then(|| value_uses(f));

        for block in &f.blocks {
            for (index, pair) in block.instructions.windows(2).enumerate() {
                let [store, copy] = pair else { unreachable!() };
                let I::Store { place, value, .. } = &store.kind else {
                    continue;
                };
                let I::AggregateCopy {
                    source,
                    destination,
                    ..
                } = &copy.kind
                else {
                    continue;
                };
                let (PlaceBase::Local(src), PlaceBase::Local(dst)) =
                    (&source.base, &destination.base)
                else {
                    continue;
                };
                let local = &f.locals[src.0 as usize];
                let target = &f.locals[dst.0 as usize];
                if place != source
                    || !source.projections.is_empty()
                    || local.kind != mir::LocalKind::Temporary
                    || references[src.0 as usize] != 2
                    || src == dst
                    || !layout::aggregate(types, source.ty)
                    || !layout::data(types, source.ty, copy.span).is_ok_and(|data| data.size != 0)
                    || target.kind == mir::LocalKind::Parameter
                {
                    continue;
                }
                // Keep the load at its original position and house its result
                // in the final private local when only the adjacent store uses it.
                let direct_load = target.kind == mir::LocalKind::User
                    && destination.projections.is_empty()
                    && destination.ty == source.ty
                    && index > 0
                    && uses.as_ref().is_some_and(|uses| {
                        uses[value.0 as usize] == 1
                            && is_readonly_load(
                                project,
                                &block.instructions[index - 1],
                                *value,
                                source.ty,
                            )
                    });
                if direct_load {
                    plan.direct_loads.insert(*value, *dst);
                    plan.eliminated_instructions.insert(copy.id);
                } else if private_copies && is_array(source.ty) {
                    plan.copies.insert(copy.id, *value);
                } else {
                    continue;
                }
                plan.eliminated_locals.insert(*src);
                plan.eliminated_instructions.insert(store.id);
            }
        }
        plan
    }
}

fn is_readonly_load(
    project: &mir::Project,
    instruction: &mir::Instruction,
    value: mir::ValueId,
    ty: mir::TypeId,
) -> bool {
    let I::Load {
        place,
        access: AccessKind::Local,
    } = &instruction.kind
    else {
        return false;
    };
    let PlaceBase::Static { symbol, .. } = &place.base else {
        return false;
    };
    instruction.results.as_slice() == [value]
        && place.ty == ty
        && is_readonly_static(project, symbol)
}

fn is_readonly_static(project: &mir::Project, symbol: &str) -> bool {
    project
        .packages
        .iter()
        .any(|package| package.statics.iter().any(|item| item.symbol == symbol))
}

pub(super) fn value_uses(f: &mir::Function) -> Vec<usize> {
    let mut uses = vec![0; f.values.len()];
    let mut count = |value: mir::ValueId| uses[value.0 as usize] += 1;
    for block in &f.blocks {
        for instruction in &block.instructions {
            instruction.kind.operands().into_iter().for_each(&mut count);
        }
        match &block.terminator.kind {
            T::Jump(edge) => edge.arguments.iter().copied().for_each(&mut count),
            T::Branch {
                condition,
                then_edge,
                else_edge,
            } => {
                count(*condition);
                then_edge
                    .arguments
                    .iter()
                    .chain(&else_edge.arguments)
                    .copied()
                    .for_each(&mut count);
            }
            T::Return(values) => values.iter().copied().for_each(&mut count),
            T::Trap(_) | T::Unreachable => {}
        }
    }
    uses
}

// The whole function must keep the stack slots private, including across
// calls, asm, and raw or ordered memory accesses.
pub(super) fn private_places(
    project: &mir::Project,
    f: &mir::Function,
    abi: &layout::AbiPlan,
) -> bool {
    private_places_where(&project.types, f, abi, |base, is_load| match base {
        PlaceBase::Local(_) => true,
        PlaceBase::Static { symbol, .. } => is_load && is_readonly_static(project, symbol),
        _ => false,
    })
}

fn private_places_where(
    types: &mir::TypeTable,
    f: &mir::Function,
    abi: &layout::AbiPlan,
    mut visit: impl FnMut(&PlaceBase, bool) -> bool,
) -> bool {
    if f.locals.iter().any(|l| l.address_taken)
        || abi.hidden.is_some()
        || f.parameters
            .iter()
            .any(|id| layout::aggregate(types, f.locals[id.0 as usize].ty))
    {
        return false;
    }
    let mut private = |place: &Place, access, is_load| {
        access == AccessKind::Local
            && place
                .projections
                .iter()
                .all(|p| matches!(p, Projection::Field { .. } | Projection::Index { .. }))
            && visit(&place.base, is_load)
    };
    f.blocks
        .iter()
        .flat_map(|b| &b.instructions)
        .all(|inst| match &inst.kind {
            I::Load { place, access } => private(place, *access, true),
            I::Store { place, access, .. } => private(place, *access, false),
            I::AggregateCopy {
                source,
                destination,
                access,
            } => private(source, *access, false) && private(destination, *access, false),
            I::AddressOf(_)
            | I::Call { .. }
            | I::InlineAssembly { .. }
            | I::BufferAlloc { .. }
            | I::BufferFree { .. }
            | I::MapMake { .. }
            | I::MapWrite { .. }
            | I::SliceMake { .. }
            | I::SliceAppend { .. } => false,
            _ => true,
        })
}
