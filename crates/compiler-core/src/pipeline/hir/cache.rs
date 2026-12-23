//! In-memory package validation. Each entry owns its source and type IDs.
use super::lower_context_to_hir;
use crate::diagnostic::{Diagnostic, FrontendError};
use crate::ir::{ast, hir};
use crate::project::{LoadedProject, PackageId, PackageSources};
use crate::source::{FileId, SourceDb, Span};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Reuses typed validation for each package.
/// Entries are process-local and never expose their snapshot-local source or type IDs.
#[derive(Debug, Default)]
pub struct SemanticCache {
    entries: BTreeMap<String, Entry>,
    revision: u64,
    #[cfg(test)]
    recomputed: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Inputs {
    root: PathBuf,
    root_name: Option<String>,
    ignored_paths: Vec<String>,
    packages: Vec<PackageInput>,
    dependencies: crate::roles::DependencyInputs,
}

#[derive(Debug, PartialEq, Eq)]
struct PackageInput {
    logical: String,
    directory: Option<PathBuf>,
    files: Vec<(
        PathBuf,
        String,
        Option<String>,
        Option<crate::roles::SourceRoles>,
    )>,
}

#[derive(Debug)]
struct Entry {
    inputs: Inputs,
    sources: SourceDb,
    // Keep typed results together with their own type universe. They are never
    // spliced into a different project's HIR or interpreted with new FileIds.
    result: Result<(hir::Project, crate::mir::Project), FrontendError>,
}

impl SemanticCache {
    /// Validate the current snapshot, rebinding all diagnostic labels by source path.
    pub fn validate(&mut self, loaded: &LoadedProject) -> Result<(), FrontendError> {
        #[cfg(test)]
        self.recomputed.clear();
        let ast = crate::ond::parse_project(loaded)?;
        let root_name = crate::project::project_name(&loaded.manifest_path).ok();
        let mut diagnostics = super::validation::import_cycles(&ast).into_vec();
        let mut current = BTreeSet::new();
        let mut changed = false;
        for package in &ast.packages {
            let key = package.logical_path.clone();
            current.insert(key.clone());
            let inputs = collect_inputs(loaded, &ast, &package.logical_path, root_name.as_deref());
            if self
                .entries
                .get(&key)
                .is_none_or(|entry| entry.inputs != inputs)
            {
                let entry = validate_entry(inputs, &key);
                self.entries.insert(key.clone(), entry);
                changed = true;
                #[cfg(test)]
                self.recomputed.push(key.clone());
            }
            let entry = &self.entries[&key];
            if let Err(error) = &entry.result {
                for diagnostic in error.diagnostics() {
                    let mut diagnostic = diagnostic.clone();
                    rebind_span(
                        &mut diagnostic.primary.span,
                        &entry.sources,
                        &loaded.sources,
                    );
                    for label in &mut diagnostic.related {
                        rebind_span(&mut label.span, &entry.sources, &loaded.sources);
                    }
                    if !diagnostics.contains(&diagnostic) {
                        diagnostics.push(diagnostic);
                    }
                }
            }
        }
        let old_len = self.entries.len();
        self.entries.retain(|key, _| current.contains(key));
        changed |= self.entries.len() != old_len;
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        if diagnostics.is_empty() {
            Ok(())
        } else {
            Err(FrontendError::new(diagnostics))
        }
    }

    /// A process-local generation for the validated package inputs.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Check whether every currently parsed owner still matches this cache's input key.
    pub fn matches_project(&self, loaded: &LoadedProject, ast: &ast::Project) -> bool {
        if self.entries.len() != ast.packages.len() {
            return false;
        }
        let root_name = crate::project::project_name(&loaded.manifest_path).ok();
        let mut expected_files = BTreeMap::new();
        for (owner, entry) in &self.entries {
            if entry.result.is_err()
                || entry.inputs.root != loaded.root
                || (entry
                    .inputs
                    .packages
                    .iter()
                    .any(|package| package.logical == ".")
                    && entry.inputs.root_name != root_name)
                || entry.inputs.ignored_paths != loaded.ignored_paths
                || entry.inputs.dependencies != *loaded.sources.dependency_inputs()
                || !ast
                    .packages
                    .iter()
                    .any(|package| package.logical_path == *owner)
            {
                return false;
            }
            for package in &entry.inputs.packages {
                let Some(current_package) = loaded
                    .packages
                    .iter()
                    .find(|current| current.logical_path == package.logical)
                else {
                    return false;
                };
                if package.directory.as_ref() != Some(&current_package.directory) {
                    return false;
                }
                for (path, text, display_path, roles) in &package.files {
                    let value = (text, display_path, roles);
                    if expected_files
                        .insert(path.clone(), value)
                        .is_some_and(|old| old != value)
                    {
                        return false;
                    }
                }
            }
        }
        let actual_files = loaded.sources.files();
        actual_files.len() == expected_files.len()
            && actual_files.iter().enumerate().all(|(index, source)| {
                let roles = loaded.sources.roles(crate::source::FileId(index));
                expected_files.get(source.path()).is_some_and(
                    |(text, display_path, expected_roles)| {
                        text.as_str() == source.text()
                            && display_path.as_deref() == source.display_path()
                            && *expected_roles == &roles.cloned()
                    },
                )
            })
    }

    /// Visit successful owner MIR snapshots in dependency-first order.
    /// Each MIR and source database retain their own IDs and are valid only during the callback.
    pub fn for_each_validated_mir(
        &self,
        mut visit: impl FnMut(&str, &crate::mir::Project, &SourceDb),
    ) {
        fn visit_owner(
            owner: &str,
            entries: &BTreeMap<String, Entry>,
            visited: &mut BTreeSet<String>,
            ordered: &mut Vec<String>,
        ) {
            if !visited.insert(owner.to_string()) {
                return;
            }
            if let Some(entry) = entries.get(owner) {
                for package in &entry.inputs.packages {
                    if package.logical != owner && entries.contains_key(&package.logical) {
                        visit_owner(&package.logical, entries, visited, ordered);
                    }
                }
                ordered.push(owner.to_string());
            }
        }

        let mut visited = BTreeSet::new();
        let mut ordered = Vec::new();
        for owner in self.entries.keys() {
            visit_owner(owner, &self.entries, &mut visited, &mut ordered);
        }
        for owner in ordered {
            let entry = &self.entries[&owner];
            if let Ok((_, mir)) = &entry.result {
                visit(&owner, mir, &entry.sources);
            }
        }
    }
}

fn collect_inputs(
    loaded: &LoadedProject,
    ast: &ast::Project,
    owner: &str,
    root_name: Option<&str>,
) -> Inputs {
    let mut pending = vec![owner.to_string()];
    let mut visited = BTreeSet::new();
    let mut packages = Vec::new();
    while let Some(logical) = pending.pop() {
        if !visited.insert(logical.clone()) {
            continue;
        }
        let package = ast
            .packages
            .iter()
            .find(|package| package.logical_path == logical);
        let files = package
            .into_iter()
            .flat_map(|package| &package.files)
            .collect::<Vec<_>>();
        for import in files.iter().flat_map(|file| &file.imports) {
            if let Ok(path) = crate::string_literal::import_path(&import.path) {
                pending.push(path);
            }
        }
        let mut files = files
            .iter()
            .map(|file| {
                let source = loaded.sources.file(file.file_id);
                (
                    source.path().to_path_buf(),
                    source.text().to_string(),
                    source.display_path().map(str::to_string),
                    loaded.sources.roles(file.file_id).cloned(),
                )
            })
            .collect::<Vec<_>>();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        packages.push(PackageInput {
            directory: loaded
                .packages
                .iter()
                .find(|package| package.logical_path == logical)
                .map(|package| package.directory.clone()),
            logical,
            files,
        });
    }
    packages.sort_by(|a, b| a.logical.cmp(&b.logical));
    Inputs {
        root: loaded.root.clone(),
        root_name: root_name
            .filter(|_| visited.contains("."))
            .map(str::to_owned),
        ignored_paths: loaded.ignored_paths.clone(),
        packages,
        dependencies: loaded.sources.dependency_inputs().clone(),
    }
}

fn validate_entry(inputs: Inputs, owner: &str) -> Entry {
    let mut loaded = LoadedProject {
        root: inputs.root.clone(),
        manifest_path: inputs.root.join("ond.toml"),
        ignored_paths: inputs.ignored_paths.clone(),
        sources: SourceDb::default(),
        packages: Vec::new(),
    };
    loaded
        .sources
        .set_dependency_inputs(inputs.dependencies.clone());
    let mut selected = BTreeSet::new();
    for package in &inputs.packages {
        let Some(directory) = &package.directory else {
            continue;
        };
        let files = package
            .files
            .iter()
            .map(|(path, text, display_path, roles)| {
                let id = if let Some(display_path) = display_path {
                    loaded.sources.add_file_with_display_path(
                        path.clone(),
                        text.clone(),
                        display_path.clone(),
                    )
                } else {
                    loaded.sources.add_file(path.clone(), text.clone())
                };
                if let Some(roles) = roles {
                    loaded.sources.set_roles(id, roles.clone());
                }
                if package.logical == owner {
                    selected.insert(id);
                }
                id
            })
            .collect();
        loaded.packages.push(PackageSources {
            id: PackageId(loaded.packages.len()),
            logical_path: package.logical.clone(),
            directory: directory.clone(),
            files,
        });
    }
    let result = crate::ond::parse_project(&loaded).and_then(|ast| {
        let hir =
            lower_context_to_hir(&loaded, &ast, Some(&selected), inputs.root_name.as_deref())?;
        let mir = crate::pipeline::lower_to_mir(&hir, false)?;
        // Package validation has external function/global references;
        // whole-project linkage checks belong to compile_loaded_project.
        for function in mir
            .packages
            .iter()
            .flat_map(|package| package.functions.iter().chain(package.initializer.iter()))
        {
            crate::mir::validate_function(&mir.types, function).map_err(|errors| {
                FrontendError::new(
                    errors
                        .into_iter()
                        .map(|error| {
                            Diagnostic::error(
                                Span::synthetic(),
                                format!(
                                    "internal MIR validation error in {}: {}",
                                    error.function, error.message
                                ),
                            )
                        })
                        .collect(),
                )
            })?;
        }
        Ok((hir, mir))
    });
    Entry {
        inputs,
        sources: loaded.sources,
        result,
    }
}

fn rebind_span(span: &mut Span, old: &SourceDb, current: &SourceDb) {
    if span.is_synthetic() {
        return;
    }
    let path = old.file(span.file).path();
    // All entry sources are part of its content key and the current snapshot.
    span.file = FileId(
        current
            .files()
            .iter()
            .position(|file| file.path() == path)
            .expect("cached diagnostic source must be present"),
    );
}

#[cfg(test)]
mod tests;
