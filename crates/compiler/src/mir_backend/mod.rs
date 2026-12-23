//! O0 MIR-only Kagura backend, with demand-driven MIR runtime helpers. No AST fallback.
mod aggregate_values;
#[cfg(test)]
mod aggregate_values_tests;
mod bounds;
#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod branch_tests;
mod buffer;
#[cfg(test)]
mod buffer_tests;
mod calls;
mod composition;
#[cfg(test)]
mod composition_tests;
#[cfg(test)]
mod conformance;
#[cfg(test)]
mod debug_tests;
mod discarded_call_results;
#[cfg(test)]
mod discarded_call_results_tests;
#[cfg(test)]
mod dispatch_tests;
mod emit;
mod fixed;
mod frame;
#[cfg(test)]
mod frame_tests;
mod function;
pub(crate) mod gc;
#[cfg(test)]
mod global_tests;
mod globals;
#[cfg(test)]
mod heap_tests;
mod initialization;
mod inline_asm;
pub mod layout;
mod local_aggregate;
#[cfg(test)]
mod local_aggregate_tests;
mod map_iteration_reuse;
#[cfg(test)]
mod map_iteration_reuse_tests;
mod maps;
#[cfg(test)]
mod maps_tests;
mod memory;
#[cfg(test)]
mod memory_tests;
mod numeric;
#[cfg(test)]
mod numeric_tests;
#[cfg(test)]
mod numeric_wide_tests;
mod ops;
#[cfg(test)]
mod ordered_tests;
mod private_array_copy;
#[cfg(test)]
mod private_array_copy_tests;
#[cfg(test)]
mod private_copy_loop_tests;
mod quotient_reuse;
#[cfg(test)]
mod quotient_reuse_tests;
mod readonly;
mod return_relay;
#[cfg(test)]
mod return_relay_tests;
pub mod runtime;
mod slices;
#[cfg(test)]
mod slices_tests;
mod strings;
#[cfg(test)]
mod strings_tests;
#[cfg(test)]
mod test_build_tests;
#[cfg(test)]
mod tests;
mod wide;
use crate::{
    diagnostic::{Diagnostic, FrontendError},
    ir::object::*,
    source::Span,
};
use ond_compiler_core::mir;
use ond_protocol::EscapeSummary;
use ond_protocol::debug::{
    DebugObject, ObjectDebugRange, ObjectFunctionDebug, ObjectUnwindRow, SourceLocation,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct CodegenOutput {
    pub objects: Vec<Object>,
    pub debug: Vec<DebugObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalPlacement {
    Stack,
    GcHeap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackingPlacement {
    Temporary,
    GcHeap,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalStoragePlacement {
    pub binding: LocalPlacement,
    pub backing: Option<BackingPlacement>,
}

/// Compute the backend's actual placement for source locals in validated owner snapshots.
/// This plans frames but does not lower functions or emit code.
pub fn local_placements(
    cache: &ond_compiler_core::SemanticCache,
) -> BTreeMap<(std::path::PathBuf, usize), LocalPlacement> {
    local_storage_placements(cache)
        .into_iter()
        .map(|(location, placement)| (location, placement.binding))
        .collect()
}

/// Report binding placement and, for descriptors, the placement of their backing storage.
pub fn local_storage_placements(
    cache: &ond_compiler_core::SemanticCache,
) -> BTreeMap<(std::path::PathBuf, usize), LocalStoragePlacement> {
    let mut summaries: BTreeMap<String, ond_protocol::EscapeSummary> = BTreeMap::new();
    let mut placements = BTreeMap::new();
    cache.for_each_validated_mir(|owner, project, sources| {
        let cached = project
            .packages
            .iter()
            .filter(|package| package.logical_path != owner)
            .map(|package| {
                (
                    package.logical_path.clone(),
                    summaries.get(&package.logical_path).cloned(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let external: gc::escape::NoEscape = summaries
            .values()
            .flat_map(|summary| {
                summary
                    .noescape
                    .iter()
                    .map(|(name, indices)| (name.clone(), indices.clone()))
            })
            .collect();
        let (noescape, emitted) = gc::escape::summarize_with_external(project, &cached, &external);
        summaries.extend(emitted);
        for package in project.packages.iter().filter(|p| p.logical_path == owner) {
            for function in &package.functions {
                let signature = mir::FunctionType {
                    variadic: false,
                    parameters: function
                        .parameters
                        .iter()
                        .map(|id| function.locals[id.0 as usize].ty)
                        .collect(),
                    returns: function.returns.clone(),
                };
                let Ok(abi) = layout::abi(&project.types, &signature, function.span) else {
                    continue;
                };
                let aggregates =
                    local_aggregate::LocalAggregates::new(&project.types, function, &abi);
                let copies = if aggregates.is_none() {
                    private_array_copy::Plan::new(project, function, &abi)
                } else {
                    private_array_copy::Plan::default()
                };
                let Ok(frame) =
                    frame::Frame::new(function, &project.types, &abi, &copies, &noescape, false)
                else {
                    continue;
                };
                for local in &function.locals {
                    if local.kind == mir::LocalKind::Temporary
                        || local.name.is_none()
                        || local.span.is_synthetic()
                        || copies.eliminated_locals.contains(&local.id)
                    {
                        continue;
                    }
                    let binding = if frame.promoted.contains(&local.id) {
                        LocalPlacement::GcHeap
                    } else {
                        LocalPlacement::Stack
                    };
                    let backing = gc::backing::is_view(&project.types, local.ty)
                        .then(|| frame.backing.placement(local.id));
                    let source = sources.file(local.span.file);
                    placements.insert(
                        (source.path().to_path_buf(), local.span.start),
                        LocalStoragePlacement { binding, backing },
                    );
                }
            }
        }
    });
    placements
}

fn error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(span, format!("Kagura MIR backend: {}", message.into()))
}

pub fn codegen_objects(project: &mir::Project) -> Result<Vec<Object>, FrontendError> {
    runtime::supply(codegen_raw(project)?.objects)
}

pub fn codegen_with_debug(
    project: &mir::Project,
    sources: &crate::source::SourceDb,
    paths: &std::collections::BTreeMap<crate::source::FileId, String>,
) -> Result<CodegenOutput, FrontendError> {
    let output = codegen_selected_with_debug(
        project,
        &project
            .packages
            .iter()
            .map(|package| package.logical_path.clone())
            .collect(),
        Some((sources, paths)),
    )?;
    runtime::supply_with_debug(output.objects, output.debug)
}

/// Runtime compilation uses this non-recursive entry after resolving its own closure.
fn codegen_raw(project: &mir::Project) -> Result<CodegenOutput, FrontendError> {
    codegen_selected_with_debug(
        project,
        &project
            .packages
            .iter()
            .map(|p| p.logical_path.clone())
            .collect(),
        None,
    )
}

/// Emit only selected packages, leaving runtime closure resolution to the final link.
/// The complete MIR remains available for cross-package layout and validation.
pub fn codegen_selected(
    project: &mir::Project,
    selected: &std::collections::BTreeSet<String>,
) -> Result<Vec<Object>, FrontendError> {
    Ok(codegen_selected_with_debug(project, selected, None)?.objects)
}

pub fn codegen_selected_with_debug(
    project: &mir::Project,
    selected: &std::collections::BTreeSet<String>,
    debug_sources: Option<(
        &crate::source::SourceDb,
        &std::collections::BTreeMap<crate::source::FileId, String>,
    )>,
) -> Result<CodegenOutput, FrontendError> {
    codegen_artifacts(project, selected, debug_sources, &BTreeMap::new()).map(|(code, _)| code)
}

/// Use escape summaries from reused dependencies and emit summaries for rebuilt packages.
pub fn codegen_artifacts(
    project: &mir::Project,
    selected: &BTreeSet<String>,
    debug_sources: Option<(
        &crate::source::SourceDb,
        &BTreeMap<crate::source::FileId, String>,
    )>,
    cached: &BTreeMap<String, Option<EscapeSummary>>,
) -> Result<(CodegenOutput, BTreeMap<String, EscapeSummary>), FrontendError> {
    let (known, summaries) = gc::escape::summarize(project, cached);
    let code = codegen_selected_using(project, selected, debug_sources, &known, function::lower)?;
    Ok((code, summaries))
}

fn codegen_selected_using(
    project: &mir::Project,
    selected: &std::collections::BTreeSet<String>,
    debug_sources: Option<(
        &crate::source::SourceDb,
        &std::collections::BTreeMap<crate::source::FileId, String>,
    )>,
    noescape: &gc::escape::NoEscape,
    lower: impl Fn(
        &mir::Project,
        &mir::Function,
        &mut emit::Emitter,
    ) -> Result<function::PendingFunctionDebug, Diagnostic>,
) -> Result<CodegenOutput, FrontendError> {
    mir::validate_project(project).map_err(|e| {
        FrontendError::new(vec![error(
            Span::synthetic(),
            format!("invalid MIR: {e:?}"),
        )])
    })?;
    let build = || -> Result<CodegenOutput, Diagnostic> {
        let mut objects = Vec::new();
        let mut debug_objects = Vec::new();
        for package in &project.packages {
            if !selected.contains(&package.logical_path) {
                continue;
            }
            let mut emitter = emit::Emitter::default();
            emitter.noescape = noescape.clone();
            let mut debug = DebugObject {
                package: package.logical_path.clone(),
                ..DebugObject::default()
            };
            let (global_data, bss, mut symbols, mut global_relocations) =
                globals::storage(&project.types, package)?;
            let (mut rodata, rodata_symbols, mut rodata_relocations) =
                readonly::storage(&project.types, package, &mut emitter.strings)?;
            symbols.extend(rodata_symbols);
            for f in package.functions.iter().chain(package.initializer.iter()) {
                let start = emitter.offset(f.span)?;
                let pending = lower(project, f, &mut emitter)?;
                let size = emitter.offset(f.span)? - start;
                let source = debug_sources
                    .and_then(|(sources, paths)| source_location(sources, paths, f.span));
                debug.functions.push(ObjectFunctionDebug {
                    symbol: f.name.clone(),
                    section: SectionKind::Text,
                    offset: start,
                    size,
                    frame_size: pending.frame_size,
                    return_address_offset: pending.return_address_offset,
                    source,
                    unwind: pending
                        .unwind
                        .into_iter()
                        .map(|row| ObjectUnwindRow {
                            offset: start + row.offset,
                            cfa_sp_offset: row.cfa_sp_offset,
                            return_address: row.return_address,
                        })
                        .collect(),
                });
                debug
                    .ranges
                    .extend(pending.ranges.into_iter().map(|range| ObjectDebugRange {
                        section: SectionKind::Text,
                        start: start + range.start,
                        end: start + range.end,
                        operation: range.operation,
                        message: range.message,
                        source: debug_sources.and_then(|(sources, paths)| {
                            source_location(sources, paths, range.span)
                        }),
                        function: f.name.clone(),
                    }));
                symbols.push(Symbol {
                    name: f.name.clone(),
                    binding: if f.name.starts_with(mir::INTERFACE_ADAPTER_PREFIX) {
                        SymbolBinding::Local
                    } else {
                        SymbolBinding::Exported
                    },
                    kind: SymbolKind::Function,
                    section: Some(SectionKind::Text),
                    offset: start,
                    size,
                });
            }
            if package.initializer.is_none()
                && let Some(name) = crate::program::initializer_symbol(package)
            {
                let start = emitter.offset(Span::synthetic())?;
                globals::initializer(&project.types, package, &mut emitter)?;
                let size = emitter.offset(Span::synthetic())? - start;
                symbols.push(Symbol {
                    name: name.clone(),
                    binding: SymbolBinding::Exported,
                    kind: SymbolKind::Function,
                    section: Some(SectionKind::Text),
                    offset: start,
                    size,
                });
                debug.functions.push(ObjectFunctionDebug {
                    symbol: name,
                    section: SectionKind::Text,
                    offset: start,
                    size,
                    frame_size: 0,
                    return_address_offset: 0,
                    source: None,
                    unwind: vec![ObjectUnwindRow {
                        offset: start,
                        cfa_sp_offset: 0,
                        return_address: ond_protocol::debug::ReturnAddressLocation::LinkRegister,
                    }],
                });
            }
            emitter.strings.write(&mut rodata, &mut symbols)?;
            composition::write_tables(package, &mut rodata, &mut symbols, &mut rodata_relocations)?;
            std::mem::take(&mut emitter.gc).write(
                &project.types,
                package,
                &mut rodata,
                &mut symbols,
                &mut rodata_relocations,
            )?;
            let (data, mut relocations) = emitter.finish()?;
            relocations.append(&mut global_relocations);
            relocations.extend(rodata_relocations);
            objects.push(Object {
                name: package.logical_path.clone(),
                sections: vec![
                    Section {
                        kind: SectionKind::Text,
                        alignment: 4,
                        memory_size: data.len() as u32,
                        data,
                    },
                    rodata,
                    global_data,
                    bss,
                ],
                symbols,
                relocations,
            });
            debug_objects.push(debug);
        }
        Ok(CodegenOutput {
            objects,
            debug: debug_objects,
        })
    };
    build().map_err(|e| FrontendError::new(vec![e]))
}

fn source_location(
    sources: &crate::source::SourceDb,
    paths: &std::collections::BTreeMap<crate::source::FileId, String>,
    span: Span,
) -> Option<SourceLocation> {
    if span.is_synthetic() {
        return None;
    }
    let file = sources.files().get(span.file.0)?;
    let (line, column) = file.line_col(span.start);
    Some(SourceLocation {
        path: paths
            .get(&span.file)
            .cloned()
            .unwrap_or_else(|| file.path().display().to_string()),
        line: u32::try_from(line).ok()?,
        column: u32::try_from(column).ok()?,
    })
}
