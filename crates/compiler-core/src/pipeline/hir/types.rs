//! Package declaration index and target-neutral type resolution.
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::ir::{ast, hir};
use crate::project::{LoadedProject, PackageId};
use crate::source::{FileId, Span};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::{
    body::{BodyLowerer, TypeScope},
    canonical_symbol_name,
};
mod visibility;

pub(super) fn method_receiver_name(receiver: &ast::Field) -> Option<(&str, bool)> {
    match &receiver.ty {
        ast::Type::Named(path) if path.segments.len() == 1 => Some((&path.segments[0].name, false)),
        ast::Type::Pointer(inner, _) => match inner.as_ref() {
            ast::Type::Named(path) if path.segments.len() == 1 => {
                Some((&path.segments[0].name, true))
            }
            _ => None,
        },
        _ => None,
    }
}

#[derive(Clone)]
pub(super) struct TypeDeclaration {
    pub(super) ty: ast::Type,
    pub(super) span: Span,
    pub(super) type_id: crate::semantic::TypeId,
}

pub(super) struct TypePackage {
    sources: std::sync::Arc<crate::source::SourceDb>,
    pub(super) import_spans: BTreeMap<(FileId, String), Span>,
    pub(super) generation: RefCell<super::generation::Collector>,
    pub(super) usage: RefCell<super::usage::Usage>,
    pub(super) generated_functions: RefCell<BTreeMap<String, hir::FuncItem>>,
    pub(super) id: PackageId,
    pub(super) logical_path: String,
    pub(super) method_owner: String,
    pub(super) imports: BTreeMap<FileId, BTreeMap<String, PackageId>>,
    pub(super) declarations: BTreeMap<String, TypeDeclaration>,
    pub(super) constants: BTreeMap<String, (Option<ast::Type>, ast::Expr)>,
    pub(super) values: BTreeSet<String>,
    pub(super) functions: BTreeMap<String, ast::Signature>,
    pub(super) methods: Vec<ast::FuncDecl>,
    pub(super) operators: Vec<ast::OperatorDecl>,
    pub(super) globals: BTreeMap<String, ast::VarSpec>,
}

pub(super) fn collect_type_universe(
    loaded: &LoadedProject,
    ast: &ast::Project,
    logical_to_package: &BTreeMap<String, PackageId>,
    types: &mut crate::semantic::TypeTable,
) -> Vec<TypePackage> {
    let sources = std::sync::Arc::new(loaded.sources.clone());
    let root_name = crate::project::project_name(&loaded.manifest_path).ok();
    ast.packages
        .iter()
        .filter_map(|package| {
            let source = loaded
                .packages
                .iter()
                .find(|candidate| candidate.logical_path == package.logical_path)?;
            let imports = package
                .files
                .iter()
                .map(|file| {
                    let names = file
                        .imports
                        .iter()
                        .filter_map(|import| {
                            let path = crate::string_literal::import_path(&import.path).ok()?;
                            let id = logical_to_package.get(&path).copied()?;
                            let name = import
                                .alias
                                .as_ref()
                                .map(|alias| alias.name.clone())
                                .unwrap_or_else(|| {
                                    path.rsplit('/').next().unwrap_or_default().to_string()
                                });
                            Some((name, id))
                        })
                        .collect();
                    (file.file_id, names)
                })
                .collect();
            let mut declarations = BTreeMap::new();
            let mut constants = BTreeMap::new();
            let mut values = BTreeSet::new();
            let mut functions = BTreeMap::new();
            let mut methods = Vec::new();
            let mut operators = Vec::new();
            let mut globals = BTreeMap::new();
            for file in &package.files {
                for decl in &file.decls {
                    match decl {
                        ast::TopLevelDecl::Const(decl) => {
                            for spec in &decl.specs {
                                for (name, value) in spec.names.iter().zip(&spec.values) {
                                    if name.name == "_" {
                                        continue;
                                    }
                                    constants.insert(
                                        name.name.clone(),
                                        (spec.ty.clone(), value.clone()),
                                    );
                                }
                            }
                        }
                        ast::TopLevelDecl::Var(decl) => {
                            for spec in &decl.specs {
                                values.extend(
                                    spec.names
                                        .iter()
                                        .filter(|n| n.name != "_")
                                        .map(|name| name.name.clone()),
                                );
                                for name in &spec.names {
                                    if name.name == "_" {
                                        continue;
                                    }
                                    globals.insert(name.name.clone(), spec.clone());
                                }
                            }
                        }
                        ast::TopLevelDecl::Func(decl) => {
                            if decl.receiver.is_some() {
                                methods.push(decl.clone());
                            } else {
                                values.insert(decl.name.name.clone());
                                functions.insert(decl.name.name.clone(), decl.signature.clone());
                            }
                        }
                        ast::TopLevelDecl::Operator(decl) => operators.push(decl.clone()),
                        _ => {}
                    }
                    let ast::TopLevelDecl::Type(decl) = decl else {
                        continue;
                    };
                    for spec in &decl.specs {
                        if spec.name.name == "_" {
                            continue;
                        }
                        let canonical_name =
                            canonical_symbol_name(&package.logical_path, &spec.name.name);
                        let type_id = types.reserve_defined(canonical_name, spec.span);
                        declarations
                            .entry(spec.name.name.clone())
                            .or_insert(TypeDeclaration {
                                ty: spec.ty.clone(),
                                span: spec.span,
                                type_id,
                            });
                    }
                }
            }
            Some(TypePackage {
                sources: sources.clone(),
                import_spans: package
                    .files
                    .iter()
                    .flat_map(|file| {
                        file.imports.iter().filter_map(move |import| {
                            let path = crate::string_literal::import_path(&import.path).ok()?;
                            let alias = import
                                .alias
                                .as_ref()
                                .map(|alias| alias.name.clone())
                                .unwrap_or_else(|| {
                                    path.rsplit('/').next().unwrap_or_default().into()
                                });
                            Some(((file.file_id, alias), import.span))
                        })
                    })
                    .collect(),
                generation: RefCell::default(),
                usage: RefCell::default(),
                id: source.id,
                logical_path: package.logical_path.clone(),
                method_owner: if package.logical_path == "." && source.directory == loaded.root {
                    root_name
                        .clone()
                        .unwrap_or_else(|| package.logical_path.clone())
                } else {
                    package.logical_path.clone()
                },
                imports,
                declarations,
                constants,
                values,
                functions,
                generated_functions: RefCell::default(),
                methods,
                operators,
                globals,
            })
        })
        .collect()
}

pub(super) fn resolve_signature(
    package_id: PackageId,
    signature: &ast::Signature,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    diagnostics: &mut Diagnostics,
) -> Option<hir::Signature> {
    let mut valid = true;
    let parameters = signature
        .params
        .iter()
        .filter_map(|parameter| {
            let ty = resolve_type(
                package_id,
                &parameter.ty,
                universe,
                types,
                false,
                &mut BTreeSet::new(),
                diagnostics,
            );
            valid &= ty.is_some();
            ty.map(|ty| hir::Parameter {
                name: parameter.name.name.clone(),
                ty,
                span: parameter.span,
            })
        })
        .collect();
    let returns = signature
        .results
        .iter()
        .filter_map(|result| {
            let ty = resolve_type(
                package_id,
                result,
                universe,
                types,
                false,
                &mut BTreeSet::new(),
                diagnostics,
            );
            valid &= ty.is_some();
            ty
        })
        .collect();
    valid.then_some(hir::Signature {
        parameters,
        variadic: signature.variadic,
        returns,
        span: signature.span,
    })
}

pub(super) fn resolve_method_signature(
    package_id: PackageId,
    receiver: &ast::Field,
    signature: &ast::Signature,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    diagnostics: &mut Diagnostics,
) -> Option<hir::Signature> {
    let mut resolved = resolve_signature(package_id, signature, universe, types, diagnostics)?;
    let receiver_ty = resolve_type(
        package_id,
        &receiver.ty,
        universe,
        types,
        false,
        &mut BTreeSet::new(),
        diagnostics,
    )?;
    resolved.parameters.insert(
        0,
        hir::Parameter {
            name: receiver.name.name.clone(),
            ty: receiver_ty,
            span: receiver.span,
        },
    );
    Some(resolved)
}

pub(super) fn resolve_defined_type(
    package_id: PackageId,
    name: &str,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    indirected: bool,
    visiting: &mut BTreeSet<crate::semantic::TypeId>,
    diagnostics: &mut Diagnostics,
) -> Option<crate::semantic::TypeId> {
    use crate::semantic::TypeKind;

    let package = universe.iter().find(|package| package.id == package_id)?;
    let declaration = package.declarations.get(name)?;
    let type_id = declaration.type_id;
    if !matches!(types.kind(type_id), Some(TypeKind::Pending)) {
        return Some(type_id);
    }
    // Indirect references need only the reserved identity. Resolve each pending
    // declaration at its own root, so a signature cannot introduce an apparent
    // cycle into the graph of bare interface embeddings.
    if indirected {
        return Some(type_id);
    }
    if visiting.contains(&type_id) {
        diagnostics.push(Diagnostic::error(
            declaration.span,
            format!("direct recursive type `{name}` is not allowed"),
        ));
        return None;
    }
    visiting.insert(type_id);
    // A declaration can be reached while a constant is being reevaluated.
    let layout_recording = types.set_struct_layout_site_recording(true);
    let underlying = resolve_type(
        package_id,
        &declaration.ty,
        universe,
        types,
        false,
        visiting,
        diagnostics,
    );
    types.set_struct_layout_site_recording(layout_recording);
    visiting.remove(&type_id);
    if let Some(underlying) = underlying {
        types.define(type_id, TypeKind::Defined { underlying });
        Some(type_id)
    } else {
        None
    }
}

pub(super) fn resolve_type(
    package_id: PackageId,
    ty: &ast::Type,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    indirected: bool,
    visiting: &mut BTreeSet<crate::semantic::TypeId>,
    diagnostics: &mut Diagnostics,
) -> Option<crate::semantic::TypeId> {
    resolve_type_in_scope(
        package_id,
        ty,
        universe,
        types,
        indirected,
        visiting,
        diagnostics,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_type_in_scope(
    package_id: PackageId,
    ty: &ast::Type,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    indirected: bool,
    visiting: &mut BTreeSet<crate::semantic::TypeId>,
    diagnostics: &mut Diagnostics,
    scope: Option<&TypeScope<'_>>,
) -> Option<crate::semantic::TypeId> {
    use crate::semantic::{InterfaceMethod, MethodKey, StructField, StructType, TypeId, TypeKind};

    match ty {
        ast::Type::Named(path) if path.segments.len() == 1 => {
            let name = &path.segments[0].name;
            let builtin = match name.as_str() {
                "bool" => Some(TypeId::BOOL),
                "u8" => Some(TypeId::U8),
                "i8" => Some(TypeId::I8),
                "u16" => Some(TypeId::U16),
                "i16" => Some(TypeId::I16),
                "u32" => Some(TypeId::U32),
                "i32" => Some(TypeId::I32),
                "f32" => Some(TypeId::F32),
                "u64" => Some(TypeId::U64),
                "i64" => Some(TypeId::I64),
                "f64" => Some(TypeId::F64),
                "q16" => Some(TypeId::Q16),
                "q32" => Some(TypeId::Q32),
                "string" => Some(TypeId::STRING),
                _ => None,
            };
            if builtin.is_some() {
                builtin
            } else if universe
                .iter()
                .find(|package| package.id == package_id)
                .is_some_and(|package| package.declarations.contains_key(name))
            {
                let declaration = universe
                    .iter()
                    .find(|package| package.id == package_id)
                    .and_then(|package| package.declarations.get(name))?;
                let owner = universe.iter().find(|package| package.id == package_id)?;
                if !owner.visible_from(declaration.span, path.span) {
                    diagnostics.push(Diagnostic::error(
                        path.span,
                        owner.visibility_error("type", name),
                    ));
                    return None;
                }
                owner
                    .usage
                    .borrow_mut()
                    .reference(path.span, declaration.span);
                resolve_defined_type(
                    package_id,
                    name,
                    universe,
                    types,
                    indirected,
                    visiting,
                    diagnostics,
                )
            } else {
                diagnostics.push(Diagnostic::error(
                    path.span,
                    format!("unknown type `{name}`"),
                ));
                None
            }
        }
        ast::Type::Named(path) if path.segments.len() == 2 => {
            let qualifier = &path.segments[0].name;
            let name = &path.segments[1].name;
            if !name.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                diagnostics.push(Diagnostic::error(
                    path.span,
                    format!("`{qualifier}.{name}` is not exported"),
                ));
                return None;
            }
            let current = universe.iter().find(|package| package.id == package_id)?;
            let target_id = current.import_from(qualifier, path.span);
            let target = universe
                .iter()
                .find(|candidate| Some(candidate.id) == target_id);
            match target {
                Some(target) if target.declarations.contains_key(name) => {
                    if !target.visible_from(target.declarations[name].span, path.span) {
                        diagnostics.push(Diagnostic::error(
                            path.span,
                            target.visibility_error("type", name),
                        ));
                        return None;
                    }
                    current.record_import(qualifier, path.span);
                    resolve_defined_type(
                        target.id,
                        name,
                        universe,
                        types,
                        indirected,
                        visiting,
                        diagnostics,
                    )
                }
                _ => {
                    diagnostics.push(Diagnostic::error(
                        path.span,
                        format!("unknown imported type `{qualifier}.{name}`"),
                    ));
                    None
                }
            }
        }
        ast::Type::Named(path) => {
            diagnostics.push(Diagnostic::error(path.span, "invalid qualified type name"));
            None
        }
        ast::Type::Pointer(inner, span) | ast::Type::RawPointer(inner, span) => {
            let inner = resolve_type_in_scope(
                package_id,
                inner,
                universe,
                types,
                true,
                visiting,
                diagnostics,
                scope,
            )?;
            let kind = if matches!(ty, ast::Type::RawPointer(..)) {
                TypeKind::RawPointer(inner)
            } else {
                TypeKind::Pointer(inner)
            };
            Some(types.intern(kind, *span))
        }
        ast::Type::Map { key, value, span } => {
            let key = resolve_type_in_scope(
                package_id,
                key,
                universe,
                types,
                true,
                visiting,
                diagnostics,
                scope,
            )?;
            let value = resolve_type_in_scope(
                package_id,
                value,
                universe,
                types,
                true,
                visiting,
                diagnostics,
                scope,
            )?;
            if types.underlying_kind(key).is_some() && !types.is_map_key(key) {
                diagnostics.push(Diagnostic::error(
                    *span,
                    "map key requires built-in value equality",
                ));
                return None;
            }
            Some(types.intern(TypeKind::Map { key, value }, *span))
        }
        ast::Type::Slice(element, span) => {
            let element = resolve_type_in_scope(
                package_id,
                element,
                universe,
                types,
                true,
                visiting,
                diagnostics,
                scope,
            )?;
            Some(types.intern(TypeKind::Slice(element), *span))
        }
        ast::Type::Array { len, element, span } => {
            let Some(len) = len else {
                diagnostics.push(Diagnostic::error(
                    *span,
                    "inferred array length requires a composite literal",
                ));
                return None;
            };
            let length = if let Some(length) = resolve_array_length(len) {
                Some(length)
            } else {
                let mut lowerer = BodyLowerer::new(package_id, universe, types);
                if let Some(scope) = scope {
                    scope.apply(&mut lowerer);
                }
                let evaluated = lowerer.constant_expr(len, None);
                match evaluated {
                    Some(hir::Expr {
                        kind: hir::ExprKind::Integer(value),
                        ..
                    }) => match u32::try_from(value) {
                        Ok(length) => Some(length),
                        Err(_) => {
                            diagnostics.push(Diagnostic::error(
                                *span,
                                "array length must be a non-negative integer constant within u32 range",
                            ));
                            None
                        }
                    },
                    _ => {
                        diagnostics.push(lowerer.failure.unwrap_or_else(|| {
                            Diagnostic::error(
                                *span,
                                "array length must be a non-negative integer constant",
                            )
                        }));
                        None
                    }
                }
            };
            let element = resolve_type_in_scope(
                package_id,
                element,
                universe,
                types,
                indirected,
                visiting,
                diagnostics,
                scope,
            );
            match (length, element) {
                (Some(length), Some(element)) => {
                    Some(types.intern(TypeKind::Array { length, element }, *span))
                }
                _ => None,
            }
        }
        ast::Type::Struct { fields, span } => {
            let mut resolved = Vec::new();
            let mut names = BTreeSet::new();
            for field in fields {
                if !names.insert(&field.name.name) {
                    diagnostics.push(Diagnostic::error(
                        field.span,
                        format!("duplicate struct field `{}`", field.name.name),
                    ));
                    return None;
                }
                let ty = resolve_type_in_scope(
                    package_id,
                    &field.ty,
                    universe,
                    types,
                    indirected,
                    visiting,
                    diagnostics,
                    scope,
                )?;
                if field.embedded
                    && !matches!(types.kind(ty), Some(TypeKind::Pending))
                    && !named_struct(types, ty)
                {
                    diagnostics.push(Diagnostic::error(
                        field.span,
                        "embedded field requires a named struct value type",
                    ));
                    return None;
                }
                resolved.push(StructField {
                    name: field.name.name.clone(),
                    ty,
                    embedded: field.embedded,
                    private_owner: (!field
                        .name
                        .name
                        .as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_uppercase))
                    .then_some(package_id),
                    span: field.span,
                });
            }
            let id = types.intern(TypeKind::Struct(StructType { fields: resolved }), *span);
            types.record_struct_layout_site(id, *span);
            Some(id)
        }
        ast::Type::Interface { members, span } => {
            let package = universe.iter().find(|package| package.id == package_id)?;
            let mut resolved = BTreeMap::new();
            for member in members {
                let (methods, at) = match member {
                    ast::InterfaceMember::Embedded(path) => {
                        let ty = resolve_type(
                            package_id,
                            &ast::Type::Named(path.clone()),
                            universe,
                            types,
                            false,
                            visiting,
                            diagnostics,
                        )?;
                        let Some(TypeKind::Interface(methods)) = types.underlying_kind(ty) else {
                            diagnostics.push(Diagnostic::error(
                                path.span,
                                "embedded interface member requires a named interface type",
                            ));
                            return None;
                        };
                        (methods.clone(), path.span)
                    }
                    ast::InterfaceMember::Method(name, signature) => {
                        if name.name == "_" {
                            diagnostics.push(Diagnostic::error(
                                name.span,
                                "blank identifier cannot name a method",
                            ));
                            return None;
                        }
                        if !super::usage::exported(&name.name) {
                            diagnostics.push(Diagnostic::error(
                                name.span,
                                format!("interface method `{}` must be exported", name.name),
                            ));
                            return None;
                        }
                        let signature = resolve_type_signature(
                            package_id,
                            signature,
                            universe,
                            types,
                            visiting,
                            diagnostics,
                            scope,
                        )?;
                        let method = InterfaceMethod {
                            key: MethodKey::new(&name.name, &package.method_owner),
                            signature,
                        };
                        (vec![method], name.span)
                    }
                };
                for method in methods {
                    if let Some(previous) =
                        resolved.insert(method.key.clone(), method.signature.clone())
                        && previous != method.signature
                    {
                        diagnostics.push(Diagnostic::error(
                            at,
                            format!("conflicting interface method `{}`", method.key.name),
                        ));
                        return None;
                    }
                }
            }
            if resolved.is_empty() {
                diagnostics.push(Diagnostic::error(
                    *span,
                    "interface requires at least one method",
                ));
                return None;
            }
            let methods = resolved
                .into_iter()
                .map(|(key, signature)| InterfaceMethod { key, signature })
                .collect();
            Some(types.intern(TypeKind::Interface(methods), *span))
        }
        ast::Type::Func { signature, span } => {
            let signature = resolve_type_signature(
                package_id,
                signature,
                universe,
                types,
                visiting,
                diagnostics,
                scope,
            )?;
            Some(types.function(signature, *span))
        }
    }
}

fn resolve_type_signature(
    package: PackageId,
    signature: &ast::TypeSignature,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    visiting: &mut BTreeSet<crate::semantic::TypeId>,
    diagnostics: &mut Diagnostics,
    scope: Option<&TypeScope<'_>>,
) -> Option<crate::semantic::FunctionType> {
    let mut resolve = |ty| {
        resolve_type_in_scope(
            package,
            ty,
            universe,
            types,
            true,
            visiting,
            diagnostics,
            scope,
        )
    };
    Some(crate::semantic::FunctionType {
        variadic: signature.variadic,
        parameters: signature
            .params
            .iter()
            .map(|parameter| resolve(&parameter.ty))
            .collect::<Option<_>>()?,
        returns: signature
            .results
            .iter()
            .map(resolve)
            .collect::<Option<_>>()?,
    })
}

pub(super) fn resolve_all_defined_types(
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    diagnostics: &mut Diagnostics,
) {
    let names = universe
        .iter()
        .flat_map(|package| {
            package
                .declarations
                .keys()
                .cloned()
                .map(|name| (package.id, name))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    for (package, name) in names {
        let _ = resolve_defined_type(
            package,
            &name,
            universe,
            types,
            false,
            &mut BTreeSet::new(),
            diagnostics,
        );
    }
    if diagnostics.is_empty() {
        for definition in types.definitions() {
            if let crate::semantic::TypeKind::Struct(structure) = &definition.kind {
                for field in &structure.fields {
                    if field.embedded && !named_struct(types, field.ty) {
                        diagnostics.push(Diagnostic::error(
                            field.span,
                            "embedded field requires a named struct value type",
                        ));
                    }
                }
            }
        }
    }
}

fn named_struct(types: &crate::semantic::TypeTable, ty: crate::semantic::TypeId) -> bool {
    use crate::semantic::TypeKind;
    matches!(types.kind(ty), Some(TypeKind::Defined { .. }))
        && matches!(types.underlying_kind(ty), Some(TypeKind::Struct(_)))
}

fn resolve_array_length(expr: &ast::Expr) -> Option<u32> {
    let ast::Expr::Literal(ast::Literal::Int(value, _)) = expr else {
        return None;
    };
    u32::try_from(crate::numeric_literal::integer(value)?).ok()
}
