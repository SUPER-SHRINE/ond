//! Definition order and reachable CFG dominance, independent of block numbering.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn operands(kind: &InstructionKind) -> Vec<ValueId> {
    let mut values = Vec::new();
    fn place(place: &Place, values: &mut Vec<ValueId>) {
        match place.base {
            PlaceBase::Pointer(id) => values.push(id),
            PlaceBase::SliceElement { slice, index } => values.extend([slice, index]),
            PlaceBase::BufferElement { handle, index } => values.extend([handle, index]),
            _ => {}
        }
        for projection in &place.projections {
            if let Projection::Index { index, .. } | Projection::Offset { index } = projection {
                values.push(*index);
            }
        }
    }
    match kind {
        InstructionKind::InlineAssembly { inputs, .. } => {
            values.extend(inputs.iter().map(|(_, value)| *value))
        }
        InstructionKind::Constant(_) | InstructionKind::LocalStorageLive(_) => {}
        InstructionKind::PackClosure { environment, .. }
        | InstructionKind::CaptureEnvironment { base: environment } => values.push(*environment),
        InstructionKind::Unary { operand, .. } | InstructionKind::Cast { value: operand, .. } => {
            values.push(*operand)
        }
        InstructionKind::Binary { lhs, rhs, .. }
        | InstructionKind::StringConcat { lhs, rhs }
        | InstructionKind::StringEqual { lhs, rhs } => values.extend([*lhs, *rhs]),
        InstructionKind::BufferAlloc { size } => values.push(*size),
        InstructionKind::BufferFree { handle }
        | InstructionKind::BufferLen { handle }
        | InstructionKind::BufferRaw { handle } => values.push(*handle),
        InstructionKind::MapMake { hint } => values.extend(*hint),
        InstructionKind::MapLen { map } => values.push(*map),
        InstructionKind::MapNext {
            map,
            bucket,
            previous,
        } => {
            values.extend([*map, *bucket, *previous]);
        }
        InstructionKind::MapLookup { map, key } => values.extend([*map, *key]),
        InstructionKind::MapWrite { map, key, value } => {
            values.extend([*map, *key]);
            values.extend(*value);
        }
        InstructionKind::SliceMake { length, capacity } => values.extend([*length, *capacity]),
        InstructionKind::SliceAppend {
            slice,
            values: items,
            ..
        } => {
            values.push(*slice);
            values.extend(items);
        }
        InstructionKind::SliceRange { slice, lo, hi } => values.extend([*slice, *lo, *hi]),
        InstructionKind::SliceMeasure { slice, .. } => values.push(*slice),
        InstructionKind::StringIndex { base, index } => values.extend([*base, *index]),
        InstructionKind::Here { path, .. } => values.push(*path),
        InstructionKind::StringConvert { value }
        | InstructionKind::InterfacePack { value, .. }
        | InstructionKind::InterfaceNarrow { value }
        | InstructionKind::InterfaceReceiver { value }
        | InstructionKind::InterfaceLookup { value, .. } => values.push(*value),
        InstructionKind::AddressOf(p) | InstructionKind::Load { place: p, .. } => {
            place(p, &mut values)
        }
        InstructionKind::Store {
            place: p, value, ..
        } => {
            place(p, &mut values);
            values.push(*value);
        }
        InstructionKind::AggregateCopy {
            source,
            destination,
            ..
        } => {
            place(source, &mut values);
            place(destination, &mut values);
        }
        InstructionKind::Check(check) => match check {
            Check::Bounds { index, length } => values.extend([*index, *length]),
            Check::SliceBounds { slice, index } => values.extend([*slice, *index]),
            Check::NonZero { value } => values.push(*value),
            Check::SignedDivisionOverflow { lhs, rhs } => values.extend([*lhs, *rhs]),
        },
        InstructionKind::Call {
            callee, arguments, ..
        } => {
            if let Callee::Indirect(value) = callee {
                values.push(*value);
            }
            values.extend(arguments);
        }
    }
    values
}

pub(super) fn validate(types: &TypeTable, f: &Function) -> Vec<ValidationError> {
    let n = f.blocks.len();
    let mut predecessors = vec![Vec::new(); n];
    let mut successors = vec![Vec::new(); n];
    let mut definitions = BTreeMap::new();
    let mut live_markers = BTreeMap::new();
    for (b, block) in f.blocks.iter().enumerate() {
        for id in &block.parameters {
            definitions.insert(*id, (b, 0usize));
        }
        for (i, instruction) in block.instructions.iter().enumerate() {
            if let InstructionKind::LocalStorageLive(id) = instruction.kind {
                live_markers.entry(id).or_insert_with(Vec::new).push((b, i));
            }
            for id in &instruction.results {
                definitions.insert(*id, (b, i + 1));
            }
        }
        let edges: Vec<&Edge> = match &block.terminator.kind {
            TerminatorKind::Jump(edge) => vec![edge],
            TerminatorKind::Branch {
                then_edge,
                else_edge,
                ..
            } => vec![then_edge, else_edge],
            _ => Vec::new(),
        };
        for edge in edges {
            let target = edge.target.0 as usize;
            if target < n {
                successors[b].push(target);
                predecessors[target].push(b);
            }
        }
    }
    let entry = f.entry.0 as usize;
    let mut reachable = BTreeSet::new();
    let mut work = vec![entry];
    while let Some(b) = work.pop() {
        if b < n && reachable.insert(b) {
            work.extend(&successors[b]);
        }
    }
    let mut dom = vec![reachable.clone(); n];
    if entry < n {
        dom[entry] = BTreeSet::from([entry]);
    }
    loop {
        let mut changed = false;
        for &b in &reachable {
            if b == entry {
                continue;
            }
            let mut set = reachable.clone();
            for p in predecessors[b].iter().filter(|p| reachable.contains(p)) {
                set = set.intersection(&dom[*p]).copied().collect();
            }
            set.insert(b);
            if set != dom[b] {
                dom[b] = set;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut errors = Vec::new();
    for (b, block) in f.blocks.iter().enumerate() {
        let mut check = |id: ValueId, position: usize| {
            let valid = match definitions.get(&id) {
                Some((owner, definition)) if *owner == b => *definition < position,
                Some((owner, _)) => !reachable.contains(&b) || dom[b].contains(owner),
                None => false,
            };
            if !valid {
                errors.push(ValidationError {
                    function: f.name.clone(),
                    block: Some(block.id),
                    message: format!(
                        "value {id:?} is used before its definition or without dominance"
                    ),
                });
            }
        };
        for (i, instruction) in block.instructions.iter().enumerate() {
            for id in operands(&instruction.kind) {
                check(id, i + 1);
            }
        }
        let mut uses = Vec::new();
        match &block.terminator.kind {
            TerminatorKind::Return(values) => uses.extend(values),
            TerminatorKind::Jump(edge) => uses.extend(&edge.arguments),
            TerminatorKind::Branch {
                condition,
                then_edge,
                else_edge,
            } => {
                uses.push(*condition);
                uses.extend(&then_edge.arguments);
                uses.extend(&else_edge.arguments);
            }
            _ => {}
        }
        for id in uses {
            check(id, usize::MAX);
        }
        for (i, instruction) in block.instructions.iter().enumerate() {
            let check_local = |place: &Place, address: bool| -> Option<LocalId> {
                let PlaceBase::Local(id) = place.base else {
                    return None;
                };
                let local = f.locals.get(id.0 as usize)?;
                let valid = if local.address_taken {
                    matches!(live_markers.get(&id).map(Vec::as_slice),
                        Some([(owner, position)]) if (*owner == b && *position < i)
                            || (*owner != b && (!reachable.contains(&b) || dom[b].contains(owner))))
                } else {
                    !address
                };
                (!valid).then_some(id)
            };
            let invalid = match &instruction.kind {
                InstructionKind::AddressOf(place) => check_local(place, true),
                InstructionKind::Load { place, .. } | InstructionKind::Store { place, .. } => {
                    check_local(place, false)
                }
                InstructionKind::AggregateCopy {
                    source,
                    destination,
                    ..
                } => check_local(source, false).or_else(|| check_local(destination, false)),
                _ => None,
            };
            if let Some(local) = invalid {
                errors.push(ValidationError {
                    function: f.name.clone(),
                    block: Some(block.id),
                    message: format!(
                        "address-taken local {local:?} is used without a dominating storage_live"
                    ),
                });
            }
        }
    }
    errors.extend(super::validate_guards::validate(types, f, &dom, &reachable));
    errors
}
