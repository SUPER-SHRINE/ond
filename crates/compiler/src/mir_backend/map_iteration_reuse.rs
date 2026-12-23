//! Prove that a map lookup returns the current iteration's existing value copy.
use super::mir;
use mir::{
    AccessKind, BlockId, Constant, Function, Instruction, InstructionKind as I, LocalId, Place,
    PlaceBase, TerminatorKind as T, TypeId, TypeKind, TypeTable, UnaryOp, ValueId,
};
use std::collections::BTreeMap;

pub(super) type Plan = BTreeMap<mir::InstructionId, ValueId>;

pub(super) fn plan(types: &TypeTable, f: &Function) -> Plan {
    prove(types, f).unwrap_or_default()
}

fn prove(types: &TypeTable, f: &Function) -> Option<Plan> {
    let mut steps = f.blocks.iter().flat_map(|b| {
        b.instructions.iter().enumerate().filter_map(move |(n, i)| {
            let I::MapNext {
                map,
                bucket,
                previous,
            } = i.kind
            else {
                return None;
            };
            Some((b, n, i, map, bucket, previous))
        })
    });
    let (header, step_position, step, map, bucket, previous) = steps.next()?;
    if steps.next().is_some() || header.id == f.entry {
        return None;
    }
    let [next_bucket, next_entry, key, value, present] = step.results[..] else {
        return None;
    };
    let map_type = f.values[map.0 as usize].ty;
    if !matches!(
        types.kind(map_type),
        Some(TypeKind::Map {
            key: TypeId::U32,
            value: TypeId::U32
        })
    ) {
        return None;
    }

    // Limit the proof to functions where plain local access and the map builtins
    // account for all storage access. Calls, pointers and assembly can expose or
    // change otherwise private state. Block parameters would introduce new copies.
    let scalar = |ty| matches!(ty, TypeId::U32 | TypeId::BOOL);
    let admitted = |ty| scalar(ty) || ty == map_type;
    let value_type = |id: ValueId| f.values[id.0 as usize].ty;
    if f.values.iter().any(|v| !admitted(v.ty))
        || f.locals.iter().any(|l| l.address_taken || !admitted(l.ty))
        || f.parameters
            .iter()
            .any(|id| !scalar(f.locals[id.0 as usize].ty))
        || f.returns.iter().any(|&ty| !scalar(ty))
    {
        return None;
    }
    let mut predecessors = vec![0; f.blocks.len()];
    let mut stores = BTreeMap::<LocalId, Vec<(BlockId, ValueId)>>::new();
    let mut fresh = None;
    for block in &f.blocks {
        if !block.parameters.is_empty() {
            return None;
        }
        for i in &block.instructions {
            match &i.kind {
                I::Load {
                    place,
                    access: AccessKind::Local,
                } if local(place).is_some() => {}
                I::Store {
                    place,
                    value,
                    access: AccessKind::Local,
                } => {
                    stores
                        .entry(local(place)?)
                        .or_default()
                        .push((block.id, *value));
                }
                I::MapMake { .. } if block.id == f.entry && fresh.is_none() => {
                    fresh = Some(i.results[0]);
                }
                I::MapWrite { .. } if block.id == f.entry => {}
                I::Constant(_)
                | I::Check(_)
                | I::MapNext { .. }
                | I::MapLookup { .. }
                | I::MapLen { .. } => {}
                I::Unary { operand, .. } if scalar(value_type(*operand)) => {}
                I::Binary { lhs, rhs, .. }
                    if scalar(value_type(*lhs)) && scalar(value_type(*rhs)) => {}
                _ => return None,
            }
        }
        match &block.terminator.kind {
            T::Jump(edge) => predecessors[edge.target.0 as usize] += 1,
            T::Branch {
                then_edge,
                else_edge,
                ..
            } => {
                predecessors[then_edge.target.0 as usize] += 1;
                predecessors[else_edge.target.0 as usize] += 1;
            }
            _ => {}
        }
    }
    if predecessors[f.entry.0 as usize] != 0 {
        return None;
    }
    let fresh = fresh?;

    // Validate the held handle and both parts of the iteration cursor. The
    // entry initializes them before any header execution. Later executions
    // can see only the cursor returned by the preceding execution of this step.
    let loads = &header.instructions[..step_position];
    let held = read_local(loads, map)?;
    let bucket = read_local(loads, bucket)?;
    let previous = read_local(loads, previous)?;
    let mut sources = f
        .locals
        .iter()
        .filter(|l| l.ty == map_type && l.id != held && l.id != previous);
    let source = sources.next()?.id;
    if held == previous || sources.next().is_some() {
        return None;
    }
    let &[(source_block, source_value)] = stores.get(&source)?.as_slice() else {
        return None;
    };
    let &[(held_block, held_value)] = stores.get(&held)?.as_slice() else {
        return None;
    };
    let entry = &f.blocks[f.entry.0 as usize];
    let mut entry_copies = Copies::default();
    for i in &entry.instructions {
        entry_copies.record(i);
    }
    if source_block != f.entry
        || source_value != fresh
        || held_block != f.entry
        || entry_copies.origin(held_value) != (fresh, false)
    {
        return None;
    }
    for (local, next) in [(bucket, next_bucket), (previous, next_entry)] {
        let cursor = stores.get(&local)?;
        let initializers = cursor
            .iter()
            .filter_map(|&(block, value)| (block == f.entry).then_some(value));
        if cursor.len() != 2
            || !cursor.contains(&(header.id, next))
            || !initializers.into_iter().any(|value| {
                entry.instructions.iter().any(|i| {
                    i.results.as_slice() == [value]
                        && matches!(
                            i.kind,
                            I::Constant(
                                Constant::Integer { bits: 0, .. }
                                    | Constant::Nil(_)
                                    | Constant::Zero(_)
                            )
                        )
                })
            })
        {
            return None;
        }
    }

    let mut copies = Copies::default();
    copies
        .locals
        .extend([(source, (fresh, false)), (held, (fresh, false))]);
    for i in &header.instructions {
        copies.record(i);
    }
    let T::Branch {
        condition,
        then_edge,
        else_edge,
    } = &header.terminator.kind
    else {
        return None;
    };
    let (test, negated) = copies.origin(*condition);
    if test != present {
        return None;
    }

    // Only follow the successful edge and unconditional continuations with
    // exactly one incoming edge, counting false edges and backedges as well.
    let mut target = if negated {
        else_edge.target
    } else {
        then_edge.target
    };
    let mut plan = Plan::new();
    while target != header.id && predecessors[target.0 as usize] == 1 {
        let block = &f.blocks[target.0 as usize];
        for i in &block.instructions {
            if let I::MapLookup {
                map,
                key: lookup_key,
            } = i.kind
                && copies.origin(map) == (fresh, false)
                && copies.origin(lookup_key) == (key, false)
            {
                plan.insert(i.id, value);
            }
            copies.record(i);
        }
        let T::Jump(edge) = &block.terminator.kind else {
            break;
        };
        target = edge.target;
    }
    Some(plan)
}

fn local(place: &Place) -> Option<LocalId> {
    match place.base {
        PlaceBase::Local(id) if place.projections.is_empty() => Some(id),
        _ => None,
    }
}

fn read_local(instructions: &[Instruction], value: ValueId) -> Option<LocalId> {
    instructions.iter().find_map(|i| match &i.kind {
        I::Load { place, .. } if i.results.as_slice() == [value] => local(place),
        _ => None,
    })
}

#[derive(Default)]
struct Copies {
    values: BTreeMap<ValueId, (ValueId, bool)>,
    locals: BTreeMap<LocalId, (ValueId, bool)>,
}

impl Copies {
    fn origin(&self, value: ValueId) -> (ValueId, bool) {
        self.values.get(&value).copied().unwrap_or((value, false))
    }

    fn record(&mut self, i: &Instruction) {
        match &i.kind {
            I::Store { place, value, .. } => {
                self.locals
                    .insert(local(place).expect("plain local"), self.origin(*value));
            }
            I::Load { place, .. } => {
                if let Some(&origin) = self.locals.get(&local(place).expect("plain local")) {
                    self.values.insert(i.results[0], origin);
                }
            }
            I::Unary {
                op: UnaryOp::LogicalNot,
                operand,
            } => {
                let (origin, negated) = self.origin(*operand);
                self.values.insert(i.results[0], (origin, !negated));
            }
            _ => {}
        }
    }
}
