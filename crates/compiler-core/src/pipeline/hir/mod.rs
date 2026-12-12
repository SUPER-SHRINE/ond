//! Package assembly and declaration validation.
use crate::diagnostic::{Diagnostic, Diagnostics, FrontendError};
use crate::ir::{ast, hir};
use crate::project::{LoadedProject, PackageId};
use crate::source::Span;
use std::collections::{BTreeMap, BTreeSet};

mod aggregate_layout;
mod body;
mod cache;
pub use cache::SemanticCache;
mod control_flow;
pub(crate) mod generation;
mod identity;
#[cfg(test)]
mod identity_tests;
mod operators;
mod types;
mod usage;
#[cfg(test)]
mod usage_tests;
mod validation;
use body::{BodyLowerer, lower_typed_body};
use control_flow::{block_can_complete_normally, return_diagnostics};
use operators::canonical_operator_symbol;
use types::{
    TypePackage, collect_type_universe, method_receiver_name, resolve_all_defined_types,
    resolve_defined_type, resolve_method_signature, resolve_signature,
};
use validation::report_duplicate_top_level;

pub(crate) fn lower_to_hir(
    loaded: &LoadedProject,
    ast: &ast::Project,
) -> Result<hir::Project, FrontendError> {
    let root_name = crate::project::project_name(&loaded.manifest_path).ok();
    lower_context_to_hir(loaded, ast, None, root_name.as_deref())
}

fn lower_context_to_hir(
    loaded: &LoadedProject,
    ast: &ast::Project,
    selected: Option<&BTreeSet<crate::source::FileId>>,
    root_name: Option<&str>,
) -> Result<hir::Project, FrontendError> {
    lower_context_with_generation(loaded, ast, selected, false, root_name)
        .map(|(project, _)| project)
}

pub(crate) fn lower_to_hir_with_generation(
    loaded: &LoadedProject,
    ast: &ast::Project,
) -> Result<(hir::Project, generation::Collected), FrontendError> {
    let root_name = crate::project::project_name(&loaded.manifest_path).ok();
    lower_context_with_generation(loaded, ast, None, true, root_name.as_deref())
}

fn lower_context_with_generation(
    loaded: &LoadedProject,
    ast: &ast::Project,
    selected: Option<&BTreeSet<crate::source::FileId>>,
    capture: bool,
    root_name: Option<&str>,
) -> Result<(hir::Project, generation::Collected), FrontendError> {
    let mut diagnostics = Diagnostics::new();
    let early_return_diagnostics = return_diagnostics(ast);
    let mut logical_to_package = BTreeMap::<String, PackageId>::new();
    for package in &loaded.packages {
        logical_to_package.insert(package.logical_path.clone(), package.id);
    }
    let mut types = crate::semantic::TypeTable::new();
    let symbols = validation::collect_symbols(ast, &logical_to_package);
    let type_universe =
        collect_type_universe(loaded, ast, &logical_to_package, &mut types, root_name);
    for package in &type_universe {
        package.generation.borrow_mut().enabled = capture;
    }
    resolve_all_defined_types(&type_universe, &mut types, &mut diagnostics);
    // Invalid definitions cannot be used by item/body lowering. Stop here instead
    // of resolving the same invalid declaration again and duplicating its error.
    if !diagnostics.is_empty() {
        diagnostics.extend(early_return_diagnostics);
        return Err(FrontendError::new(diagnostics.into_vec()));
    }
    if selected.is_some() {
        diagnostics.extend(validation::duplicate_declarations(ast));
    }

    let mut packages = Vec::new();
    for package in &ast.packages {
        let source_package = loaded
            .packages
            .iter()
            .find(|candidate| candidate.logical_path == package.logical_path)
            .expect("loaded and parsed packages must align");

        let expected_name = if package.logical_path == "." {
            "main".to_string()
        } else {
            package
                .logical_path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string()
        };

        let mut package_names = BTreeSet::new();
        let mut imports = Vec::new();
        let mut import_names_by_file = BTreeMap::new();
        let mut seen_top_level = BTreeMap::<String, Span>::new();
        let mut seen_methods = BTreeMap::<(String, String), Span>::new();
        let mut seen_operators = BTreeSet::new();
        let mut files = Vec::new();
        let mut items = Vec::new();
        let mut statics = Vec::new();

        for file in &package.files {
            let mut import_names = BTreeMap::<String, PackageId>::new();
            let mut aliases_by_path = BTreeMap::<String, String>::new();
            files.push(hir::File {
                file_id: file.file_id,
                package_name: file.package.name.clone(),
            });
            package_names.insert(file.package.name.clone());
            if file.package.name != expected_name {
                diagnostics.push(Diagnostic::error(
                    file.package.span,
                    format!(
                        "package `{}` must declare `package {expected_name}`",
                        package.logical_path
                    ),
                ));
            }
            if package.logical_path == "." {
                let path = loaded.sources.file(file.file_id).path();
                if path.file_name().is_some_and(|name| name == "main.ond") {
                    // found root main file
                }
            }

            for import in &file.imports {
                let logical = match crate::string_literal::import_path(&import.path) {
                    Ok(path) => path,
                    Err(message) => {
                        diagnostics.push(Diagnostic::error(import.span, message));
                        continue;
                    }
                };
                if logical == "." {
                    diagnostics.push(Diagnostic::error(
                        import.span,
                        "project root `main` package cannot be imported",
                    ));
                    continue;
                }
                if let Some(package_id) = logical_to_package.get(&logical).copied() {
                    let name = import
                        .alias
                        .as_ref()
                        .map(|alias| alias.name.as_str())
                        .unwrap_or_else(|| logical.rsplit('/').next().unwrap_or_default());
                    if name == "_" {
                        diagnostics.push(Diagnostic::error(
                            import.span,
                            "blank identifier cannot be used as an import alias",
                        ));
                        continue;
                    }
                    if let Some(previous) = aliases_by_path.insert(logical.clone(), name.into())
                        && previous != name
                    {
                        diagnostics.push(Diagnostic::error(
                            import.span,
                            format!(
                                "import path `{logical}` uses conflicting aliases `{previous}` and `{name}`"
                            ),
                        ));
                    }
                    if let Some(previous) = import_names.insert(name.into(), package_id)
                        && previous != package_id
                    {
                        diagnostics.push(Diagnostic::error(
                            import.span,
                            format!("ambiguous imported package `{name}`"),
                        ));
                    }
                    if !imports.contains(&package_id) {
                        imports.push(package_id);
                    }
                } else {
                    let mut diagnostic =
                        Diagnostic::error(import.span, format!("unknown import path `{logical}`"));
                    if let Some(ignored) = loaded.ignored_paths.iter().find(|ignored| {
                        logical.as_str() == ignored.as_str()
                            || logical
                                .strip_prefix(ignored.as_str())
                                .is_some_and(|suffix| suffix.starts_with('/'))
                    }) {
                        diagnostic = diagnostic.with_note(format!(
                            "`{ignored}` is excluded from source discovery by ond.toml resolve.ignore"
                        ));
                    }
                    diagnostics.push(diagnostic);
                }
            }

            for decl in &file.decls {
                if selected.is_some_and(|selected| !selected.contains(&file.file_id)) {
                    continue;
                }
                match decl {
                    ast::TopLevelDecl::Const(decl) => {
                        for spec in &decl.specs {
                            for name in &spec.names {
                                report_duplicate_top_level(
                                    &mut diagnostics,
                                    &mut seen_top_level,
                                    &name.name,
                                    name.span,
                                );
                            }
                            let mut lowerer = BodyLowerer::new_with_sources(
                                source_package.id,
                                &type_universe,
                                &mut types,
                                &loaded.sources,
                            );
                            let values = lowerer.lower_constant_spec(spec);
                            let diagnostic = lowerer.failure.take();
                            drop(lowerer);
                            if let Some(diagnostic) = diagnostic {
                                diagnostics.push(diagnostic);
                            }
                            if let Some(values) = values {
                                for (name, value) in spec
                                    .names
                                    .iter()
                                    .filter(|name| name.name != "_")
                                    .zip(&values)
                                {
                                    if matches!(
                                        types.underlying_kind(value.ty),
                                        Some(
                                            crate::semantic::TypeKind::Array { .. }
                                                | crate::semantic::TypeKind::Struct(_)
                                        )
                                    ) {
                                        statics.push(hir::Static {
                                            symbol: canonical_symbol_name(
                                                &package.logical_path,
                                                &name.name,
                                            ),
                                            value: value.clone(),
                                            exported: name
                                                .name
                                                .as_bytes()
                                                .first()
                                                .is_some_and(u8::is_ascii_uppercase),
                                            span: name.span,
                                        });
                                    }
                                }
                                items.push(hir::Item::Const(hir::ConstItem {
                                    names: spec
                                        .names
                                        .iter()
                                        .filter(|n| n.name != "_")
                                        .map(|n| n.name.clone())
                                        .collect(),
                                    values,
                                    span: spec.span,
                                }));
                            }
                        }
                    }
                    ast::TopLevelDecl::Var(decl) => {
                        for spec in &decl.specs {
                            for name in &spec.names {
                                report_duplicate_top_level(
                                    &mut diagnostics,
                                    &mut seen_top_level,
                                    &name.name,
                                    name.span,
                                );
                            }
                            let mut lowerer = BodyLowerer::new_with_sources(
                                source_package.id,
                                &type_universe,
                                &mut types,
                                &loaded.sources,
                            );
                            let item = lowerer.lower_global(spec);
                            if lowerer.failure.is_none() && item.globals.len() != spec.names.len() {
                                lowerer.failure = Some(Diagnostic::error(
                                    spec.span,
                                    "global initializer lowering is not implemented",
                                ));
                            }
                            if let Some(diagnostic) = lowerer.failure.take() {
                                diagnostics.push(diagnostic);
                            }
                            for item in lowerer.take_statics() {
                                if !statics
                                    .iter()
                                    .any(|existing: &hir::Static| existing.symbol == item.symbol)
                                {
                                    statics.push(item);
                                }
                            }
                            items.push(hir::Item::Var(item));
                        }
                    }
                    ast::TopLevelDecl::Type(decl) => {
                        for spec in &decl.specs {
                            if spec.name.name == "_" {
                                diagnostics.push(Diagnostic::error(
                                    spec.span,
                                    "blank identifier cannot name a type",
                                ));
                                continue;
                            }
                            report_duplicate_top_level(
                                &mut diagnostics,
                                &mut seen_top_level,
                                &spec.name.name,
                                spec.name.span,
                            );
                            if let Some(ty) = resolve_defined_type(
                                source_package.id,
                                &spec.name.name,
                                &type_universe,
                                &mut types,
                                false,
                                &mut BTreeSet::new(),
                                &mut diagnostics,
                            ) {
                                items.push(hir::Item::Type(hir::TypeItem {
                                    name: spec.name.name.clone(),
                                    ty,
                                    span: spec.span,
                                }));
                            }
                        }
                    }
                    ast::TopLevelDecl::Operator(decl) => {
                        let receiver = &decl.signature.params[0];
                        let Some((receiver_name, _)) = method_receiver_name(receiver) else {
                            diagnostics.push(Diagnostic::error(
                                receiver.span,
                                "operator receiver must be a local named type or pointer to one",
                            ));
                            continue;
                        };
                        if !type_universe
                            .iter()
                            .find(|candidate| candidate.id == source_package.id)
                            .is_some_and(|candidate| {
                                candidate.declarations.contains_key(receiver_name)
                            })
                        {
                            diagnostics.push(Diagnostic::error(
                                receiver.span,
                                "operator receiver type must be declared in the same package",
                            ));
                            continue;
                        }
                        let key = (
                            receiver_name.to_string(),
                            decl.name,
                            decl.signature.params.len(),
                        );
                        if !seen_operators.insert(key) {
                            diagnostics.push(Diagnostic::error(
                                decl.span,
                                "duplicate operator declaration for the same receiver and arity",
                            ));
                            continue;
                        }
                        let Some(signature) = resolve_signature(
                            source_package.id,
                            &decl.signature,
                            &type_universe,
                            &mut types,
                            &mut diagnostics,
                        ) else {
                            continue;
                        };
                        let parameter_count = signature.parameters.len();
                        let valid_arity = match decl.name {
                            ast::OperatorName::Add | ast::OperatorName::Sub => {
                                matches!(parameter_count, 1 | 2)
                            }
                            ast::OperatorName::Mul
                            | ast::OperatorName::Div
                            | ast::OperatorName::Rem
                            | ast::OperatorName::Index => parameter_count == 2,
                            ast::OperatorName::IndexSet => parameter_count == 3,
                            ast::OperatorName::Len => parameter_count == 1,
                        };
                        if !valid_arity {
                            diagnostics.push(Diagnostic::error(
                                decl.signature.span,
                                "operator has an invalid parameter count",
                            ));
                            continue;
                        }
                        let valid_returns = if decl.name == ast::OperatorName::IndexSet {
                            signature.returns.is_empty()
                        } else {
                            signature.returns.len() == 1
                        };
                        if !valid_returns {
                            diagnostics.push(Diagnostic::error(
                                decl.signature.span,
                                "operator must return exactly one value (`[]=` returns none)",
                            ));
                            continue;
                        }
                        if decl.name == ast::OperatorName::Len
                            && signature.returns != [crate::semantic::TypeId::U32]
                        {
                            diagnostics.push(Diagnostic::error(
                                decl.signature.span,
                                "operator len must return u32",
                            ));
                            continue;
                        }
                        if !decl.signature.result_names.is_empty()
                            && block_can_complete_normally(&decl.body)
                        {
                            diagnostics.push(Diagnostic::error(
                                decl.body.span,
                                "missing return in operator",
                            ));
                            continue;
                        }
                        let parameter_types = signature
                            .parameters
                            .iter()
                            .map(|parameter| parameter.ty)
                            .collect::<Vec<_>>();
                        let Some((body, function_statics)) = lower_typed_body(
                            source_package.id,
                            &signature,
                            &decl.signature.result_names,
                            &decl.body,
                            true,
                            &type_universe,
                            &mut types,
                            &loaded.sources,
                            &mut diagnostics,
                        ) else {
                            continue;
                        };
                        statics.extend(function_statics);
                        let canonical_name = canonical_operator_symbol(
                            &package.logical_path,
                            decl.name,
                            &parameter_types,
                            &types,
                            &type_universe,
                        );
                        items.push(hir::Item::Func(hir::FuncItem {
                            name: canonical_name.clone(),
                            receiver: None,
                            signature,
                            body,
                            span: decl.span,
                            canonical_name,
                        }));
                    }
                    ast::TopLevelDecl::Func(decl) => {
                        if let Some(receiver) = &decl.receiver {
                            if decl.name.name == "_" {
                                diagnostics.push(Diagnostic::error(
                                    decl.name.span,
                                    "blank identifier cannot name a method",
                                ));
                                continue;
                            }
                            let Some((receiver_name, _)) = method_receiver_name(receiver) else {
                                diagnostics.push(Diagnostic::error(
                                    receiver.span,
                                    "method receiver must be a local named type or pointer to one",
                                ));
                                continue;
                            };
                            if !type_universe
                                .iter()
                                .find(|candidate| candidate.id == source_package.id)
                                .is_some_and(|candidate| {
                                    candidate.declarations.contains_key(receiver_name)
                                })
                            {
                                diagnostics.push(Diagnostic::error(
                                    receiver.span,
                                    "method receiver type must be declared in the same package",
                                ));
                                continue;
                            }
                            let Some(signature) = resolve_method_signature(
                                source_package.id,
                                receiver,
                                &decl.signature,
                                &type_universe,
                                &mut types,
                                &mut diagnostics,
                            ) else {
                                continue;
                            };
                            let receiver_type = signature.parameters[0].ty;
                            let receiver_base_type = match types.kind(receiver_type) {
                                Some(crate::semantic::TypeKind::Pointer(pointee)) => *pointee,
                                _ => receiver_type,
                            };
                            if matches!(
                                types.underlying_kind(receiver_base_type),
                                Some(crate::semantic::TypeKind::Interface(_))
                            ) {
                                diagnostics.push(Diagnostic::error(
                                    receiver.span,
                                    "interface receivers cannot declare concrete methods",
                                ));
                                continue;
                            }
                            let key = (receiver_name.to_string(), decl.name.name.clone());
                            if seen_methods.insert(key, decl.name.span).is_some() {
                                diagnostics.push(Diagnostic::error(
                                    decl.name.span,
                                    format!(
                                        "duplicate method `{receiver_name}.{}`",
                                        decl.name.name
                                    ),
                                ));
                                continue;
                            }
                            if let Some(crate::semantic::TypeKind::Struct(structure)) =
                                types.underlying_kind(receiver_base_type)
                                && structure
                                    .fields
                                    .iter()
                                    .any(|field| field.name == decl.name.name)
                            {
                                diagnostics.push(Diagnostic::error(
                                    decl.name.span,
                                    format!(
                                        "method `{}` conflicts with a field of `{receiver_name}`",
                                        decl.name.name
                                    ),
                                ));
                                continue;
                            }
                            if !decl.signature.results.is_empty()
                                && block_can_complete_normally(&decl.body)
                            {
                                diagnostics.push(Diagnostic::error(
                                    decl.body.span,
                                    format!("missing return in method `{}`", decl.name.name),
                                ));
                            }
                            let Some((body, function_statics)) = lower_typed_body(
                                source_package.id,
                                &signature,
                                &decl.signature.result_names,
                                &decl.body,
                                true,
                                &type_universe,
                                &mut types,
                                &loaded.sources,
                                &mut diagnostics,
                            ) else {
                                continue;
                            };
                            for item in function_statics {
                                if !statics
                                    .iter()
                                    .any(|existing: &hir::Static| existing.symbol == item.symbol)
                                {
                                    statics.push(item);
                                }
                            }
                            items.push(hir::Item::Func(hir::FuncItem {
                                name: decl.name.name.clone(),
                                receiver: signature
                                    .parameters
                                    .first()
                                    .map(|parameter| parameter.ty),
                                signature,
                                body,
                                span: decl.span,
                                canonical_name: canonical_method_symbol(
                                    &package.logical_path,
                                    receiver_name,
                                    &decl.name.name,
                                ),
                            }));
                            continue;
                        }
                        if decl.name.name == "_" {
                            diagnostics.push(Diagnostic::error(
                                decl.name.span,
                                "blank identifier cannot name a function",
                            ));
                            continue;
                        }
                        report_duplicate_top_level(
                            &mut diagnostics,
                            &mut seen_top_level,
                            &decl.name.name,
                            decl.name.span,
                        );
                        if !decl.signature.results.is_empty()
                            && block_can_complete_normally(&decl.body)
                        {
                            diagnostics.push(Diagnostic::error(
                                decl.body.span,
                                format!("missing return in function `{}`", decl.name.name),
                            ));
                        }
                        if let Some(signature) = resolve_signature(
                            source_package.id,
                            &decl.signature,
                            &type_universe,
                            &mut types,
                            &mut diagnostics,
                        ) {
                            let Some((body, function_statics)) = lower_typed_body(
                                source_package.id,
                                &signature,
                                &decl.signature.result_names,
                                &decl.body,
                                false,
                                &type_universe,
                                &mut types,
                                &loaded.sources,
                                &mut diagnostics,
                            ) else {
                                continue;
                            };
                            for item in function_statics {
                                if !statics
                                    .iter()
                                    .any(|existing: &hir::Static| existing.symbol == item.symbol)
                                {
                                    statics.push(item);
                                }
                            }
                            let canonical_name =
                                canonical_symbol_name(&package.logical_path, &decl.name.name);
                            items.push(hir::Item::Func(hir::FuncItem {
                                name: decl.name.name.clone(),
                                receiver: None,
                                signature,
                                body,
                                span: decl.span,
                                canonical_name,
                            }));
                        }
                    }
                }
            }
            import_names_by_file.insert(file.file_id, import_names);
        }

        if package_names.len() > 1 {
            diagnostics.push(Diagnostic::error(
                package
                    .files
                    .first()
                    .map(|file| file.package.span)
                    .unwrap_or(Span::synthetic()),
                format!(
                    "all files in package `{}` must use the same package clause",
                    package.logical_path
                ),
            ));
        }
        diagnostics.extend(validation::import_declaration_conflicts(
            type_universe
                .iter()
                .find(|package| package.id == source_package.id)
                .expect("loaded and indexed packages must align"),
            &symbols,
            &import_names_by_file,
        ));

        packages.push(hir::Package {
            id: source_package.id,
            name: expected_name,
            logical_path: package.logical_path.clone(),
            imports: imports.into_iter().collect(),
            import_names: import_names_by_file,
            files,
            items,
            statics,
            generated_functions: Vec::new(),
            initializer: None,
        });
    }

    for definition in types.definitions() {
        if let crate::semantic::TypeKind::Map { key, .. } = definition.kind
            && types.underlying_kind(key).is_some()
            && !types.is_map_key(key)
        {
            diagnostics.push(Diagnostic::error(
                definition.span,
                "map key requires built-in value equality",
            ));
        }
    }
    aggregate_layout::validate(&mut types, &mut diagnostics);

    validation::validate_project(loaded, ast, selected, &packages, &symbols, &mut diagnostics);

    if diagnostics.is_empty() {
        for ((source, package), lowered) in ast.packages.iter().zip(&type_universe).zip(&packages) {
            usage::validate(source, package, lowered, &types, selected, &mut diagnostics);
        }
    }

    if diagnostics.is_empty() {
        for package in &mut packages {
            let source = type_universe.iter().find(|p| p.id == package.id).unwrap();
            package.generated_functions = source.generated_functions.take().into_values().collect();
        }
        let initialization_order = Vec::new();
        let project = hir::Project {
            types,
            symbols,
            packages,
            entry_package: PackageId(0),
            initialization_order,
        };
        let generation = if capture {
            generation::collect(&project, ast, &type_universe)
        } else {
            generation::Collected::default()
        };
        Ok((project, generation))
    } else {
        Err(FrontendError::new(diagnostics.into_vec()))
    }
}

fn canonical_symbol_name(package_path: &str, identifier: &str) -> String {
    if package_path == "." {
        format!("main.{identifier}")
    } else {
        format!("{package_path}.{identifier}")
    }
}

pub(super) fn canonical_method_symbol(package_path: &str, receiver: &str, method: &str) -> String {
    let package = if package_path == "." {
        "main"
    } else {
        package_path
    };
    format!("{package}.\u{1f}method.{receiver}.{method}")
}
