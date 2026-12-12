//! A conservative interprocedural proof for borrowed managed parameters.
use super::backing;
use crate::mir_backend::mir;
use mir::{Callee, InstructionKind as I, Place, PlaceBase, TerminatorKind as T, TypeKind, ValueId};
use ond_protocol::{ESCAPE_SUMMARY_POINTER_VERSION, ESCAPE_SUMMARY_VERSION, EscapeSummary};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::mir_backend) type NoEscape = BTreeMap<String, Vec<u32>>;

pub(in crate::mir_backend) fn summarize(
    project: &mir::Project,
    cached: &BTreeMap<String, Option<EscapeSummary>>,
) -> (NoEscape, BTreeMap<String, EscapeSummary>) {
    summarize_with_external(project, cached, &NoEscape::new())
}

pub(in crate::mir_backend) fn summarize_with_external(
    project: &mir::Project,
    cached: &BTreeMap<String, Option<EscapeSummary>>,
    external: &NoEscape,
) -> (NoEscape, BTreeMap<String, EscapeSummary>) {
    let mut known = external.clone();
    for package in &project.packages {
        if let Some(Some(summary)) = cached.get(&package.logical_path)
            && matches!(
                summary.version,
                ESCAPE_SUMMARY_POINTER_VERSION | ESCAPE_SUMMARY_VERSION
            )
        {
            for f in &package.functions {
                if let Some(indices) = summary.noescape.get(&f.name) {
                    let indices = indices
                        .iter()
                        .copied()
                        .filter(|index| {
                            let Some(id) = f.parameters.get(*index as usize) else {
                                return false;
                            };
                            let ty = f.locals[id.0 as usize].ty;
                            matches!(
                                project.types.underlying_kind(ty),
                                Some(TypeKind::Pointer(_))
                            ) || (summary.version == ESCAPE_SUMMARY_VERSION
                                && backing::pointer_free(&project.types, ty))
                        })
                        .collect();
                    known.insert(f.name.clone(), indices);
                }
            }
        }
    }
    let source = project
        .packages
        .iter()
        .filter(|p| !cached.contains_key(&p.logical_path));
    loop {
        let mut changed = false;
        for f in source.clone().flat_map(|p| &p.functions) {
            let escaping = f
                .blocks
                .iter()
                .flat_map(|block| {
                    let operands = block
                        .instructions
                        .iter()
                        .flat_map(|instruction| escaping_operands(&instruction.kind, &known));
                    operands.chain(escaping_terminator(&block.terminator.kind))
                })
                .collect::<BTreeSet<_>>();
            let mut indices = f.parameters.iter().enumerate().filter_map(|(n, local)| {
                let parameter = f.locals.get(local.0 as usize)?;
                if parameter.address_taken || !matches!(project.types.underlying_kind(parameter.ty), Some(TypeKind::Pointer(_))) {
                    return None;
                }
                let escapes = f.blocks.iter().flat_map(|block| &block.instructions).any(|instruction| {
                    matches!(instruction.kind, I::Load { place: Place { base: PlaceBase::Local(id), .. }, .. }
                        if id == *local && instruction.results.iter().any(|value| escaping.contains(value)))
                    || matches!(instruction.kind, I::AddressOf(Place { base: PlaceBase::Local(id), .. }) if id == *local)
                });
                (!escapes).then_some(n as u32)
            }).collect::<Vec<_>>();
            indices.extend(backing::Plan::new(&project.types, f, &known).borrowed);
            indices.sort_unstable();
            if !indices.is_empty() && known.get(&f.name) != Some(&indices) {
                changed = true;
                known.insert(f.name.clone(), indices);
            }
        }
        if !changed {
            break;
        }
    }
    let packages = source
        .map(|p| {
            let noescape = p
                .functions
                .iter()
                .filter_map(|f| Some((f.name.clone(), known.get(&f.name)?.clone())))
                .collect();
            (
                p.logical_path.clone(),
                EscapeSummary {
                    version: ESCAPE_SUMMARY_VERSION,
                    noescape,
                },
            )
        })
        .collect();
    (known, packages)
}

pub(in crate::mir_backend) fn escaping_operands(kind: &I, known: &NoEscape) -> Vec<ValueId> {
    match kind {
        I::Load { .. } | I::AggregateCopy { .. } => Vec::new(),
        I::Store { value, .. } => vec![*value],
        I::Call {
            callee: Callee::Direct(callee),
            arguments,
            ..
        } => arguments
            .iter()
            .enumerate()
            .filter_map(|(n, value)| {
                (!known
                    .get(callee)
                    .is_some_and(|indices| indices.contains(&(n as u32))))
                .then_some(*value)
            })
            .collect(),
        _ => kind.operands(),
    }
}

pub(in crate::mir_backend) fn escaping_terminator(term: &T) -> Vec<ValueId> {
    match term {
        T::Return(values) => values.clone(),
        T::Jump(edge) => edge.arguments.clone(),
        T::Branch {
            then_edge,
            else_edge,
            ..
        } => then_edge
            .arguments
            .iter()
            .chain(&else_edge.arguments)
            .copied()
            .collect(),
        T::Unreachable | T::Trap(_) => Vec::new(),
    }
}
