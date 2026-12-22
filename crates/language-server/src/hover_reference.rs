use std::collections::{BTreeMap, HashSet};

use compiler::ir::ast;
use compiler::source::Span;

use crate::completion::{
    CompletionScope, ProjectCompletionType, completion_imported_package,
    completion_type_declaration, project_completion_type_for_name,
    resolve_project_completion_struct_type,
};

#[derive(Debug, Clone, Copy)]
pub struct ResolvedReference {
    pub target: ResolvedTarget,
    pub reference: Span,
}

#[derive(Debug, Clone, Copy)]
pub enum ResolvedTarget {
    Declaration(Span),
    Package(usize),
}

#[derive(Debug, Clone)]
pub struct LocalValueReference {
    pub name: String,
    pub reference: Span,
    pub ty: Option<ast::Type>,
}

#[derive(Debug, Clone)]
pub struct ResolvedFieldReference {
    pub declaration: Span,
    pub reference: Span,
    pub name: String,
    pub ty: ast::Type,
}

pub fn resolve_field_reference(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    offset: usize,
) -> Option<ResolvedFieldReference> {
    let (ty, field) = match find_reference(file, offset)? {
        Reference::Name {
            path,
            segment: 1,
            function,
            position: NamePosition::Value | NamePosition::Captured,
        } if path.segments.len() == 2 => {
            let base = &path.segments[0];
            let ty = type_for_name(package, function, &base.name, offset).or_else(|| {
                crate::completion::project_value_type_for_name(
                    project, package, file, &base.name, offset,
                )
            })?;
            (ty, &path.segments[1])
        }
        Reference::Field {
            base,
            field,
            function,
        } => (
            resolve_expr_type(project, package, file, function, base, offset)?,
            field,
        ),
        Reference::CompositeKey { ty, path, .. } => (ty.clone(), &path.segments[0]),
        _ => return None,
    };
    let declaration = resolve_composite_field(project, package, file, &ty, &field.name, 0)?;
    let ty = field_type_in_project(project, package, file, &ty, &field.name, 0)?;
    Some(ResolvedFieldReference {
        declaration,
        reference: field.span,
        name: field.name.clone(),
        ty,
    })
}

pub fn resolve_local_value_reference(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    offset: usize,
) -> Option<LocalValueReference> {
    if let Some((_, _, name, _)) = find_short_declaration(file, offset) {
        return Some(LocalValueReference {
            name: name.name.clone(),
            reference: name.span,
            ty: None,
        });
    }
    if let Some((function, name)) = find_local_declaration(file, offset) {
        return Some(LocalValueReference {
            name: name.name.clone(),
            reference: name.span,
            ty: local_binding_info(Some(function), &name.name, offset)
                .and_then(|binding| binding.ty),
        });
    }
    let (function, name) = match reference_with_literal_key(project, package, file, offset)? {
        Reference::LocalDeclaration { name, function, .. } => (function, name),
        Reference::Name {
            path,
            segment: 0,
            function: Some(function),
            position: NamePosition::Value | NamePosition::Captured,
        } => (function, path.segments.first()?),
        _ => return None,
    };
    let binding = local_binding_info(Some(function), &name.name, offset)?;
    Some(LocalValueReference {
        name: name.name.clone(),
        reference: name.span,
        ty: binding.ty,
    })
}

pub fn resolve_local_binding_declaration(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    offset: usize,
) -> Option<Span> {
    if let Some((function, declaration, name, scope_depth)) = find_short_declaration(file, offset) {
        return Some(
            local_binding_info(Some(function), &name.name, declaration.span.start)
                .filter(|binding| binding.scope_depth == scope_depth)
                .map_or(name.span, |binding| binding.declaration),
        );
    }
    if let Some((_function, name)) = find_local_declaration(file, offset) {
        return Some(name.span);
    }
    match reference_with_literal_key(project, package, file, offset)? {
        Reference::LocalDeclaration { name, .. } => Some(name.span),
        Reference::Name {
            path,
            segment: 0,
            function: Some(function),
            position: NamePosition::Value | NamePosition::Captured,
        } => local_binding_info(Some(function), &path.segments.first()?.name, offset)
            .map(|binding| binding.declaration),
        _ => None,
    }
}

pub fn resolve_reference(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    offset: usize,
) -> Option<ResolvedReference> {
    if let Some((function, decl, name, scope_depth)) = find_short_declaration(file, offset) {
        let target = local_binding_info(Some(function), &name.name, decl.span.start)
            .filter(|binding| binding.scope_depth == scope_depth)
            .map_or(name.span, |binding| binding.declaration);
        return Some(ResolvedReference {
            target: ResolvedTarget::Declaration(target),
            reference: name.span,
        });
    }
    let reference = reference_with_literal_key(project, package, file, offset)?;
    match reference {
        Reference::LocalDeclaration { name, function, .. } => {
            let target = if let Some((_, decl, _, depth)) =
                find_short_in_block(function.body(), function, offset, 0)
            {
                local_binding_info(Some(function), &name.name, decl.span.start)
                    .filter(|binding| binding.scope_depth == depth)
                    .map_or(name.span, |binding| binding.declaration)
            } else {
                name.span
            };
            Some(ResolvedReference {
                target: ResolvedTarget::Declaration(target),
                reference: name.span,
            })
        }
        Reference::Name {
            path,
            segment,
            function,
            position,
        } => resolve_name(
            project, package, file, function, path, segment, offset, position,
        ),
        Reference::Field {
            base,
            field,
            function,
        } => {
            let ty = resolve_expr_type(project, package, file, function, base, offset)?;
            let addressable = crate::completion::project_completion_expr_is_addressable(
                project, package, file, function, base,
            );
            let declaration = resolve_composite_field(project, package, file, &ty, &field.name, 0)
                .or_else(|| {
                    resolve_method(project, package, file, &ty, &field.name, addressable)
                })?;
            Some(ResolvedReference {
                target: ResolvedTarget::Declaration(declaration),
                reference: field.span,
            })
        }
        Reference::CompositeKey { ty, path, .. } => {
            let field = &path.segments[0];
            let declaration = resolve_composite_field(project, package, file, ty, &field.name, 0)?;
            Some(ResolvedReference {
                target: ResolvedTarget::Declaration(declaration),
                reference: field.span,
            })
        }
    }
}

fn resolve_method(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    ty: &ast::Type,
    name: &str,
    addressable: bool,
) -> Option<Span> {
    resolve_method_direct(project, package, file, ty, name, addressable, true).or_else(|| {
        let (package, file, ty) = implicit_method_dereference_type(project, package, file, ty, 0)?;
        resolve_method_direct(project, package, file, &ty, name, false, false)
    })
}

fn resolve_method_direct(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    ty: &ast::Type,
    name: &str,
    addressable: bool,
    allow_implicit_conversion: bool,
) -> Option<Span> {
    let (path, pointer_depth) = method_receiver_path(ty, 0)?;
    match path.segments.as_slice() {
        [base] => method_in_package(
            package,
            &base.name,
            pointer_depth,
            name,
            false,
            addressable,
            allow_implicit_conversion,
        ),
        [alias, base] => {
            if !is_exported(&base.name) || !is_exported(name) {
                return None;
            }
            let import_path = import_path_for_alias(file, &alias.name)?;
            let imported = project
                .packages
                .iter()
                .find(|candidate| candidate.logical_path == import_path)?;
            method_in_package(
                imported,
                &base.name,
                pointer_depth,
                name,
                true,
                addressable,
                allow_implicit_conversion,
            )
        }
        _ => None,
    }
}

fn implicit_method_dereference_type<'a>(
    project: &'a ast::Project,
    package: &'a ast::Package,
    file: &'a ast::File,
    ty: &ast::Type,
    depth: usize,
) -> Option<(&'a ast::Package, &'a ast::File, ast::Type)> {
    if depth > 16 {
        return None;
    }
    match ty {
        ast::Type::Pointer(inner, _) => Some((package, file, (**inner).clone())),
        ast::Type::Named(path) => match path.segments.as_slice() {
            [name] => {
                let ty = find_type(package, &name.name)?;
                implicit_method_dereference_type(project, package, file, ty, depth + 1)
            }
            [alias, name] => {
                let import_path = import_path_for_alias(file, &alias.name)?;
                let imported = project
                    .packages
                    .iter()
                    .find(|candidate| candidate.logical_path == import_path)?;
                let ty = find_type(imported, &name.name)?;
                let ty = qualify_imported_type(ty.clone(), alias);
                implicit_method_dereference_type(project, package, file, &ty, depth + 1)
            }
            _ => None,
        },
        _ => None,
    }
}

fn method_receiver_path(ty: &ast::Type, pointer_depth: usize) -> Option<(&ast::Path, usize)> {
    match ty {
        ast::Type::Named(path) => Some((path, pointer_depth)),
        ast::Type::Pointer(inner, _) => method_receiver_path(inner, pointer_depth + 1),
        _ => None,
    }
}

fn method_in_package(
    package: &ast::Package,
    receiver_name: &str,
    pointer_depth: usize,
    method_name: &str,
    external: bool,
    addressable: bool,
    allow_implicit_conversion: bool,
) -> Option<Span> {
    for file in &package.files {
        for decl in &file.decls {
            if let ast::TopLevelDecl::Func(method) = decl
                && let Some(receiver) = &method.receiver
                && exact_receiver_name(&receiver.ty).is_some_and(
                    |(candidate_name, receiver_pointer)| {
                        candidate_name == receiver_name
                            && (usize::from(receiver_pointer) == pointer_depth
                                || (allow_implicit_conversion
                                    && (usize::from(receiver_pointer) + 1 == pointer_depth
                                        || (addressable
                                            && usize::from(receiver_pointer)
                                                == pointer_depth + 1))))
                    },
                )
                && method.name.name == method_name
                && (!external || is_exported(method_name))
            {
                return Some(method.name.span);
            }
        }
    }
    None
}

fn exact_receiver_name(ty: &ast::Type) -> Option<(&str, bool)> {
    match ty {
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

fn find_short_declaration(
    file: &ast::File,
    offset: usize,
) -> Option<(CompletionScope<'_>, &ast::ShortVarDecl, &ast::Ident, usize)> {
    file.decls.iter().find_map(|decl| {
        let scope = match decl {
            ast::TopLevelDecl::Func(function) => CompletionScope::Function(function),
            ast::TopLevelDecl::Operator(operator) => CompletionScope::Operator(operator),
            _ => return None,
        };
        find_short_in_block(scope.body(), scope, offset, 0)
    })
}

fn find_local_declaration(
    file: &ast::File,
    offset: usize,
) -> Option<(CompletionScope<'_>, &ast::Ident)> {
    file.decls.iter().find_map(|decl| {
        let scope = match decl {
            ast::TopLevelDecl::Func(function) => CompletionScope::Function(function),
            ast::TopLevelDecl::Operator(operator) => CompletionScope::Operator(operator),
            _ => return None,
        };
        if let Some(receiver) = scope.receiver()
            && contains(receiver.name.span, offset)
        {
            return Some((scope, &receiver.name));
        }
        if let Some(parameter) = scope
            .params()
            .iter()
            .find(|parameter| contains(parameter.name.span, offset))
        {
            return Some((scope, &parameter.name));
        }
        if let Some((name, _)) = scope
            .named_results()
            .find(|(name, _)| contains(name.span, offset))
        {
            return Some((scope, name));
        }
        find_declared_name_in_block(scope.body(), offset).map(|name| (scope, name))
    })
}

fn find_declared_name_in_block(block: &ast::Block, offset: usize) -> Option<&ast::Ident> {
    block
        .statements
        .iter()
        .find_map(|statement| match statement {
            ast::Stmt::Const(decl) => decl
                .specs
                .iter()
                .flat_map(|spec| &spec.names)
                .find(|name| contains(name.span, offset)),
            ast::Stmt::Var(decl) => decl
                .specs
                .iter()
                .flat_map(|spec| &spec.names)
                .find(|name| contains(name.span, offset)),
            ast::Stmt::ShortVar(decl) => decl.names.iter().find(|name| contains(name.span, offset)),
            ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
                find_declared_name_in_block(block, offset)
            }
            ast::Stmt::Defer(defer) => crate::util::deferred_lambda(defer)
                .and_then(|body| find_declared_name_in_block(body, offset)),
            ast::Stmt::If(statement) => statement
                .init
                .as_deref()
                .and_then(|init| find_declared_name_in_stmt(init, offset))
                .or_else(|| find_declared_name_in_block(&statement.then_block, offset))
                .or_else(|| {
                    statement
                        .else_branch
                        .as_deref()
                        .and_then(|branch| find_declared_name_in_stmt(branch, offset))
                }),
            ast::Stmt::Switch(stmt) => stmt
                .clauses
                .iter()
                .find_map(|clause| find_declared_name_in_block(&clause.body, offset)),
            ast::Stmt::For(statement) => {
                let header = match &statement.kind {
                    ast::ForKind::Iteration { bindings, .. } => {
                        bindings.iter().find(|name| contains(name.span, offset))
                    }
                    ast::ForKind::ThreeClause { init, post, .. } => init
                        .as_deref()
                        .and_then(|init| find_declared_name_in_stmt(init, offset))
                        .or_else(|| {
                            post.as_deref()
                                .and_then(|post| find_declared_name_in_stmt(post, offset))
                        }),
                    _ => None,
                };
                header.or_else(|| find_declared_name_in_block(&statement.body, offset))
            }
            _ => None,
        })
}

fn find_declared_name_in_stmt(statement: &ast::Stmt, offset: usize) -> Option<&ast::Ident> {
    match statement {
        ast::Stmt::Const(decl) => decl
            .specs
            .iter()
            .flat_map(|spec| &spec.names)
            .find(|name| contains(name.span, offset)),
        ast::Stmt::Var(decl) => decl
            .specs
            .iter()
            .flat_map(|spec| &spec.names)
            .find(|name| contains(name.span, offset)),
        ast::Stmt::ShortVar(decl) => decl.names.iter().find(|name| contains(name.span, offset)),
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
            find_declared_name_in_block(block, offset)
        }
        _ => None,
    }
}

fn find_short_in_block<'a>(
    block: &'a ast::Block,
    function: CompletionScope<'a>,
    offset: usize,
    scope_depth: usize,
) -> Option<(
    CompletionScope<'a>,
    &'a ast::ShortVarDecl,
    &'a ast::Ident,
    usize,
)> {
    block.statements.iter().find_map(|stmt| match stmt {
        ast::Stmt::ShortVar(decl) => decl
            .names
            .iter()
            .find(|name| contains(name.span, offset))
            .map(|name| (function, decl, name, scope_depth)),
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
            find_short_in_block(block, function, offset, scope_depth + 1)
        }
        ast::Stmt::If(stmt) => stmt
            .init
            .as_deref()
            .and_then(|stmt| find_short_in_stmt(stmt, function, offset, scope_depth + 1))
            .or_else(|| find_short_in_block(&stmt.then_block, function, offset, scope_depth + 2))
            .or_else(|| {
                stmt.else_branch
                    .as_deref()
                    .and_then(|stmt| find_short_in_stmt(stmt, function, offset, scope_depth + 1))
            }),
        ast::Stmt::Switch(stmt) => stmt.clauses.iter().find_map(|clause| {
            find_short_in_block(&clause.body, function, offset, scope_depth + 1)
        }),
        ast::Stmt::For(stmt) => {
            let header = if let ast::ForKind::ThreeClause { init, post, .. } = &stmt.kind {
                init.as_deref()
                    .and_then(|stmt| find_short_in_stmt(stmt, function, offset, scope_depth + 1))
                    .or_else(|| {
                        post.as_deref().and_then(|stmt| {
                            find_short_in_stmt(stmt, function, offset, scope_depth + 1)
                        })
                    })
            } else {
                None
            };
            header.or_else(|| find_short_in_block(&stmt.body, function, offset, scope_depth + 2))
        }
        _ => None,
    })
}

fn find_short_in_stmt<'a>(
    stmt: &'a ast::Stmt,
    function: CompletionScope<'a>,
    offset: usize,
    scope_depth: usize,
) -> Option<(
    CompletionScope<'a>,
    &'a ast::ShortVarDecl,
    &'a ast::Ident,
    usize,
)> {
    match stmt {
        ast::Stmt::ShortVar(decl) => decl
            .names
            .iter()
            .find(|name| contains(name.span, offset))
            .map(|name| (function, decl, name, scope_depth)),
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
            find_short_in_block(block, function, offset, scope_depth + 1)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NamePosition {
    Value,
    Captured,
    Type,
}

enum Reference<'a> {
    LocalDeclaration {
        name: &'a ast::Ident,
        function: CompletionScope<'a>,
        named_result: bool,
    },
    Name {
        path: &'a ast::Path,
        segment: usize,
        function: Option<CompletionScope<'a>>,
        position: NamePosition,
    },
    Field {
        base: &'a ast::Expr,
        field: &'a ast::Ident,
        function: Option<CompletionScope<'a>>,
    },
    CompositeKey {
        ty: &'a ast::Type,
        path: &'a ast::Path,
        function: Option<CompletionScope<'a>>,
    },
}

fn reference_with_literal_key<'a>(
    project: &'a ast::Project,
    package: &'a ast::Package,
    file: &'a ast::File,
    offset: usize,
) -> Option<Reference<'a>> {
    let reference = find_reference(file, offset)?;
    if let Reference::CompositeKey { ty, path, function } = reference
        && is_map_literal_type(project, package, file, ty)
    {
        return Some(Reference::Name {
            path,
            segment: 0,
            function,
            position: NamePosition::Value,
        });
    }
    Some(reference)
}

fn is_map_literal_type<'a>(
    project: &'a ast::Project,
    mut package: &'a ast::Package,
    mut file: &'a ast::File,
    mut ty: &'a ast::Type,
) -> bool {
    let mut visited = HashSet::new();
    loop {
        let ast::Type::Named(path) = ty else {
            return matches!(ty, ast::Type::Map { .. });
        };
        let name = match path.segments.as_slice() {
            [name] => name,
            [alias, name] if is_exported(&name.name) => {
                let Some(imported) = completion_imported_package(project, file, &alias.name) else {
                    return false;
                };
                package = imported;
                name
            }
            _ => return false,
        };
        let Some(declaration) = completion_type_declaration(package, &name.name) else {
            return false;
        };
        if !visited.insert((package.logical_path.as_str(), name.name.as_str())) {
            return false;
        }
        (ty, file) = declaration;
    }
}

pub(crate) fn callable_declaration_at(file: &ast::File, offset: usize) -> Option<(Span, bool)> {
    let Reference::LocalDeclaration {
        function,
        named_result,
        ..
    } = find_reference(file, offset)?
    else {
        return None;
    };
    Some((function.body().span, named_result))
}

pub(crate) fn is_value_name_reference(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    span: Span,
) -> bool {
    matches!(
        reference_with_literal_key(project, package, file, span.start),
        Some(Reference::Name { path, segment: 0, position: NamePosition::Value | NamePosition::Captured, .. })
            if path.segments[0].span == span
    )
}

pub(crate) fn callable_binding_visible_at(
    file: &ast::File,
    declaration: Span,
    offset: usize,
) -> bool {
    let Some(Reference::LocalDeclaration { name, function, .. }) =
        find_reference(file, declaration.start)
    else {
        return false;
    };
    local_binding_info(Some(function), &name.name, offset)
        .is_some_and(|binding| binding.declaration == declaration)
}

fn local_declaration<'a>(
    names: impl IntoIterator<Item = &'a ast::Ident>,
    offset: usize,
    function: CompletionScope<'a>,
    named_result: bool,
) -> Option<Reference<'a>> {
    let name = names.into_iter().find(|name| contains(name.span, offset))?;
    Some(Reference::LocalDeclaration {
        name,
        function,
        named_result,
    })
}

fn find_in_callable_signature<'a>(
    signature: &'a ast::Signature,
    offset: usize,
    function: CompletionScope<'a>,
    type_scope: Option<CompletionScope<'a>>,
) -> Option<Reference<'a>> {
    local_declaration(signature.result_names.values(), offset, function, true)
        .or_else(|| {
            local_declaration(
                signature.params.iter().map(|param| &param.name),
                offset,
                function,
                false,
            )
        })
        .or_else(|| {
            signature
                .params
                .iter()
                .map(|param| &param.ty)
                .chain(&signature.results)
                .find_map(|ty| find_in_type(ty, offset, type_scope))
        })
}

fn resolve_name(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    function: Option<CompletionScope<'_>>,
    path: &ast::Path,
    segment: usize,
    offset: usize,
    position: NamePosition,
) -> Option<ResolvedReference> {
    let type_position = position == NamePosition::Type;
    let ident = path.segments.get(segment)?;
    if path.segments.len() == 1 {
        if !type_position && let Some(binding) = local_binding_info(function, &ident.name, offset) {
            return Some(ResolvedReference {
                target: ResolvedTarget::Declaration(binding.declaration),
                reference: ident.span,
            });
        }
        let declaration = if type_position {
            type_declaration(package, &ident.name)
        } else {
            top_level_declaration(package, &ident.name)
        }?;
        return Some(ResolvedReference {
            target: ResolvedTarget::Declaration(declaration),
            reference: ident.span,
        });
    }

    if type_position && path.segments.len() >= 3 {
        return None;
    }

    let base = &path.segments[0];
    if segment == 0 {
        if !type_position && let Some(binding) = local_binding_info(function, &base.name, offset) {
            return Some(ResolvedReference {
                target: ResolvedTarget::Declaration(binding.declaration),
                reference: base.span,
            });
        }
        let import_path = import_path_for_alias(file, &base.name)?;
        let package_index = project
            .packages
            .iter()
            .position(|candidate| candidate.logical_path == import_path)?;
        return Some(ResolvedReference {
            target: ResolvedTarget::Package(package_index),
            reference: base.span,
        });
    }

    if (type_position || !has_local_binding(function, &base.name, offset))
        && let Some(import_path) = import_path_for_alias(file, &base.name)
    {
        if path.segments.len() != 2 {
            return None;
        }
        let imported = project
            .packages
            .iter()
            .find(|candidate| candidate.logical_path == import_path)?;
        let declaration = if type_position {
            type_declaration(imported, &ident.name)
        } else {
            top_level_declaration(imported, &ident.name)
        }?;
        if !is_exported(&ident.name) {
            return None;
        }
        return Some(ResolvedReference {
            target: ResolvedTarget::Declaration(declaration),
            reference: ident.span,
        });
    }

    if type_position {
        return None;
    }

    let declaration = if path.segments.len() > 2 {
        let mut current =
            project_completion_type_for_name(project, package, file, function, &base.name, offset)?;
        let mut addressable = position != NamePosition::Captured;
        for member in &path.segments[1..segment] {
            let (_, next, dereferenced) = resolve_chain_field(project, current, &member.name)?;
            addressable |= dereferenced;
            current = next;
        }
        resolve_chain_field(project, current.clone(), &ident.name)
            .map(|(span, ..)| span)
            .or_else(|| {
                if current.external && !is_exported(&ident.name) {
                    return None;
                }
                resolve_method(
                    project,
                    current.package,
                    current.file,
                    &current.ty,
                    &ident.name,
                    addressable,
                )
            })?
    } else {
        let ty = type_for_name(package, function, &base.name, offset).or_else(|| {
            crate::completion::project_value_type_for_name(
                project, package, file, &base.name, offset,
            )
        })?;
        resolve_composite_field(project, package, file, &ty, &ident.name, 0)
            .or_else(|| resolve_method(project, package, file, &ty, &ident.name, true))?
    };
    Some(ResolvedReference {
        target: ResolvedTarget::Declaration(declaration),
        reference: ident.span,
    })
}

fn resolve_chain_field<'a>(
    project: &'a ast::Project,
    current: ProjectCompletionType<'a>,
    name: &str,
) -> Option<(Span, ProjectCompletionType<'a>, bool)> {
    let (fields, package, file, external, pointer_depth) =
        resolve_project_completion_struct_type(project, current, 0, 0)?;
    if external && !is_exported(name) {
        return None;
    }
    let field = fields.into_iter().find(|field| field.name.name == name)?;
    Some((
        field.name.span,
        ProjectCompletionType {
            ty: field.ty,
            package,
            file,
            external,
        },
        pointer_depth > 0,
    ))
}

fn type_declaration(package: &ast::Package, name: &str) -> Option<Span> {
    package.files.iter().find_map(|file| {
        file.decls.iter().find_map(|decl| {
            let ast::TopLevelDecl::Type(decl) = decl else {
                return None;
            };
            decl.specs
                .iter()
                .find(|spec| spec.name.name == name)
                .map(|spec| spec.name.span)
        })
    })
}

fn top_level_declaration(package: &ast::Package, name: &str) -> Option<Span> {
    package.files.iter().find_map(|file| {
        file.decls.iter().find_map(|decl| match decl {
            ast::TopLevelDecl::Const(decl) => decl
                .specs
                .iter()
                .flat_map(|spec| &spec.names)
                .find(|ident| ident.name == name)
                .map(|ident| ident.span),
            ast::TopLevelDecl::Var(decl) => decl
                .specs
                .iter()
                .flat_map(|spec| &spec.names)
                .find(|ident| ident.name == name)
                .map(|ident| ident.span),
            ast::TopLevelDecl::Type(decl) => decl
                .specs
                .iter()
                .find(|spec| spec.name.name == name)
                .map(|spec| spec.name.span),
            ast::TopLevelDecl::Func(decl) => {
                (decl.receiver.is_none() && decl.name.name == name).then_some(decl.name.span)
            }
            ast::TopLevelDecl::Operator(_) => None,
        })
    })
}

fn find_reference(file: &ast::File, offset: usize) -> Option<Reference<'_>> {
    for decl in &file.decls {
        let found = match decl {
            ast::TopLevelDecl::Const(decl) => decl.specs.iter().find_map(|spec| {
                spec.ty
                    .as_ref()
                    .and_then(|ty| find_in_type(ty, offset, None))
                    .or_else(|| {
                        spec.values
                            .iter()
                            .find_map(|expr| find_in_expr(expr, offset, None))
                    })
            }),
            ast::TopLevelDecl::Var(decl) => decl.specs.iter().find_map(|spec| {
                spec.ty
                    .as_ref()
                    .and_then(|ty| find_in_type(ty, offset, None))
                    .or_else(|| {
                        spec.values
                            .iter()
                            .find_map(|expr| find_in_expr(expr, offset, None))
                    })
            }),
            ast::TopLevelDecl::Type(decl) => decl
                .specs
                .iter()
                .find_map(|spec| find_in_type(&spec.ty, offset, None)),
            ast::TopLevelDecl::Func(function) => {
                let scope = CompletionScope::Function(function);
                function
                    .receiver
                    .as_ref()
                    .and_then(|receiver| {
                        local_declaration([&receiver.name], offset, scope, false)
                            .or_else(|| find_in_type(&receiver.ty, offset, Some(scope)))
                    })
                    .or_else(|| {
                        find_in_callable_signature(&function.signature, offset, scope, Some(scope))
                    })
                    .or_else(|| find_in_block(&function.body, offset, scope))
            }
            ast::TopLevelDecl::Operator(operator) => {
                let scope = CompletionScope::Operator(operator);
                find_in_callable_signature(&operator.signature, offset, scope, Some(scope))
                    .or_else(|| find_in_block(&operator.body, offset, scope))
            }
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

fn find_in_block<'a>(
    block: &'a ast::Block,
    offset: usize,
    function: CompletionScope<'a>,
) -> Option<Reference<'a>> {
    block
        .statements
        .iter()
        .find_map(|stmt| find_in_stmt(stmt, offset, function))
}

fn find_in_stmt<'a>(
    stmt: &'a ast::Stmt,
    offset: usize,
    function: CompletionScope<'a>,
) -> Option<Reference<'a>> {
    let context = Some(function);
    match stmt {
        ast::Stmt::InlineAssembly(statement) => statement
            .bindings
            .iter()
            .find_map(|binding| find_in_expr(&binding.value, offset, context)),
        ast::Stmt::Const(decl) => decl.specs.iter().find_map(|spec| {
            local_declaration(&spec.names, offset, function, false)
                .or_else(|| {
                    spec.ty
                        .as_ref()
                        .and_then(|ty| find_in_type(ty, offset, context))
                })
                .or_else(|| {
                    spec.values
                        .iter()
                        .find_map(|expr| find_in_expr(expr, offset, context))
                })
        }),
        ast::Stmt::Var(decl) => decl.specs.iter().find_map(|spec| {
            local_declaration(&spec.names, offset, function, false)
                .or_else(|| {
                    spec.ty
                        .as_ref()
                        .and_then(|ty| find_in_type(ty, offset, context))
                })
                .or_else(|| {
                    spec.values
                        .iter()
                        .find_map(|expr| find_in_expr(expr, offset, context))
                })
        }),
        ast::Stmt::ShortVar(decl) => local_declaration(&decl.names, offset, function, false)
            .or_else(|| {
                decl.values
                    .iter()
                    .find_map(|expr| find_in_expr(expr, offset, context))
            }),
        ast::Stmt::Assign(stmt) => stmt
            .targets
            .iter()
            .chain(&stmt.values)
            .find_map(|expr| find_in_expr(expr, offset, context)),
        ast::Stmt::Expr(stmt) => find_in_expr(&stmt.expr, offset, context),
        ast::Stmt::Return(stmt) => stmt
            .values
            .iter()
            .find_map(|expr| find_in_expr(expr, offset, context)),
        ast::Stmt::Defer(stmt) => find_in_expr(&stmt.call, offset, Some(function)),
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
            find_in_block(block, offset, function)
        }
        ast::Stmt::If(stmt) => stmt
            .init
            .as_deref()
            .and_then(|stmt| find_in_stmt(stmt, offset, function))
            .or_else(|| find_in_expr(&stmt.condition, offset, context))
            .or_else(|| find_in_block(&stmt.then_block, offset, function))
            .or_else(|| {
                stmt.else_branch
                    .as_deref()
                    .and_then(|stmt| find_in_stmt(stmt, offset, function))
            }),
        ast::Stmt::Switch(stmt) => find_in_expr(&stmt.subject, offset, context).or_else(|| {
            stmt.clauses.iter().find_map(|clause| {
                clause
                    .labels
                    .iter()
                    .find_map(|label| find_in_expr(label, offset, context))
                    .or_else(|| find_in_block(&clause.body, offset, function))
            })
        }),
        ast::Stmt::For(stmt) => {
            let header = match &stmt.kind {
                ast::ForKind::Infinite => None,
                ast::ForKind::Iteration { bindings, source } => context
                    .and_then(|scope| local_declaration(bindings, offset, scope, false))
                    .or_else(|| find_in_expr(source, offset, context)),
                ast::ForKind::While(expr) => find_in_expr(expr, offset, context),
                ast::ForKind::ThreeClause {
                    init,
                    condition,
                    post,
                } => init
                    .as_deref()
                    .and_then(|stmt| find_in_stmt(stmt, offset, function))
                    .or_else(|| {
                        condition
                            .as_ref()
                            .and_then(|expr| find_in_expr(expr, offset, context))
                    })
                    .or_else(|| {
                        post.as_deref()
                            .and_then(|stmt| find_in_stmt(stmt, offset, function))
                    }),
            };
            header.or_else(|| find_in_block(&stmt.body, offset, function))
        }
        ast::Stmt::Break(_)
        | ast::Stmt::Continue(_)
        | ast::Stmt::Fallthrough(_)
        | ast::Stmt::Trap { .. } => None,
    }
}

fn find_in_expr<'a>(
    expr: &'a ast::Expr,
    offset: usize,
    function: Option<CompletionScope<'a>>,
) -> Option<Reference<'a>> {
    match expr {
        ast::Expr::Lambda {
            signature, body, ..
        } => {
            let scope = CompletionScope::Lambda(signature, body);
            find_in_callable_signature(signature, offset, scope, function).or_else(|| {
                let mut reference = find_in_block(body, offset, scope)?;
                // Captures resolve in the enclosing scope if the literal has no binding.
                let binding = match &mut reference {
                    Reference::Name {
                        path,
                        function: current,
                        position: NamePosition::Value | NamePosition::Captured,
                        ..
                    }
                    | Reference::CompositeKey {
                        path,
                        function: current,
                        ..
                    } => path.segments.first().map(|name| (name, current)),
                    Reference::Field {
                        base,
                        function: current,
                        ..
                    } => selector_base_binding(base).map(|name| (name, current)),
                    _ => None,
                };
                if let Some((name, current)) = binding
                    && current.is_some_and(|current| current.body().span == body.span)
                    && !has_local_binding(*current, &name.name, offset)
                {
                    let captured = local_binding_info(function, &name.name, offset)
                        .is_some_and(|binding| !binding.is_const);
                    *current = function;
                    if captured && let Reference::Name { position, .. } = &mut reference {
                        *position = NamePosition::Captured;
                    }
                }
                Some(reference)
            })
        }
        ast::Expr::Name(path) => path
            .segments
            .iter()
            .position(|ident| contains(ident.span, offset))
            .map(|segment| Reference::Name {
                path,
                segment,
                function,
                position: NamePosition::Value,
            }),
        ast::Expr::Selector { base, field, .. } => {
            if contains(field.span, offset) {
                Some(Reference::Field {
                    base,
                    field,
                    function,
                })
            } else {
                find_in_expr(base, offset, function)
            }
        }
        ast::Expr::Unary { expr, .. } => find_in_expr(expr, offset, function),
        ast::Expr::Binary { lhs, rhs, .. } => {
            find_in_expr(lhs, offset, function).or_else(|| find_in_expr(rhs, offset, function))
        }
        ast::Expr::Call { callee, args, .. } => {
            find_in_expr(callee, offset, function).or_else(|| {
                args.iter()
                    .find_map(|arg| find_in_expr(arg, offset, function))
            })
        }
        ast::Expr::Index { base, index, .. } => {
            find_in_expr(base, offset, function).or_else(|| find_in_expr(index, offset, function))
        }
        ast::Expr::SliceRange { base, lo, hi, .. } => [base, lo, hi]
            .into_iter()
            .find_map(|part| find_in_expr(part, offset, function)),
        ast::Expr::MakeSlice { ty, args, .. } => find_in_type(ty, offset, function).or_else(|| {
            args.iter()
                .find_map(|arg| find_in_expr(arg, offset, function))
        }),
        ast::Expr::Spread(expr, _) => find_in_expr(expr, offset, function),
        ast::Expr::Cast { expr, ty, .. } => {
            find_in_expr(expr, offset, function).or_else(|| find_in_type(ty, offset, function))
        }
        ast::Expr::Composite { ty, elements, .. } => {
            find_in_type(ty, offset, function).or_else(|| {
                elements.iter().find_map(|element| {
                    if let Some(ast::Expr::Name(path)) = element.key.as_ref() {
                        if path.segments.len() == 1 && contains(path.segments[0].span, offset) {
                            return Some(Reference::CompositeKey { ty, path, function });
                        }
                    }
                    element
                        .key
                        .as_ref()
                        .and_then(|key| find_in_expr(key, offset, function))
                        .or_else(|| find_in_expr(&element.value, offset, function))
                })
            })
        }
        ast::Expr::Literal(_) => None,
    }
}

fn selector_base_binding(expr: &ast::Expr) -> Option<&ast::Ident> {
    match expr {
        ast::Expr::Name(path) => path.segments.first(),
        ast::Expr::Selector { base, .. }
        | ast::Expr::Index { base, .. }
        | ast::Expr::SliceRange { base, .. } => selector_base_binding(base),
        ast::Expr::Unary { expr, .. } => selector_base_binding(expr),
        ast::Expr::Call { callee, .. } => selector_base_binding(callee),
        _ => None,
    }
}

fn resolve_composite_field(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    ty: &ast::Type,
    name: &str,
    depth: usize,
) -> Option<Span> {
    if depth > 16 {
        return None;
    }
    match ty {
        ast::Type::Pointer(inner, _) => {
            resolve_composite_field(project, package, file, inner, name, depth + 1)
        }
        ast::Type::Struct { .. } => resolve_field(package, ty, name, depth),
        ast::Type::Named(path) if path.segments.len() == 1 => {
            resolve_field(package, ty, name, depth)
        }
        ast::Type::Named(path) if path.segments.len() == 2 => {
            if !is_exported(&path.segments[1].name) || !is_exported(name) {
                return None;
            }
            let import_path = import_path_for_alias(file, &path.segments[0].name)?;
            let imported = project
                .packages
                .iter()
                .find(|candidate| candidate.logical_path == import_path)?;
            let imported_ty = find_type(imported, &path.segments[1].name)?;
            resolve_field(imported, imported_ty, name, depth + 1)
        }
        _ => None,
    }
}

fn find_in_type<'a>(
    ty: &'a ast::Type,
    offset: usize,
    function: Option<CompletionScope<'a>>,
) -> Option<Reference<'a>> {
    match ty {
        ast::Type::Named(path) => type_path_reference(path, offset, function),
        ast::Type::Pointer(inner, _)
        | ast::Type::RawPointer(inner, _)
        | ast::Type::Slice(inner, _) => find_in_type(inner, offset, function),
        ast::Type::Map { key, value, .. } => {
            find_in_type(key, offset, function).or_else(|| find_in_type(value, offset, function))
        }
        ast::Type::Array { len, element, .. } => len
            .as_ref()
            .and_then(|len| find_in_expr(len, offset, function))
            .or_else(|| find_in_type(element, offset, function)),
        ast::Type::Struct { fields, .. } => fields
            .iter()
            .find_map(|field| find_in_type(&field.ty, offset, function)),
        ast::Type::Func { signature, .. } => signature_reference(signature, offset, function),
        ast::Type::Interface { members, .. } => members.iter().find_map(|member| match member {
            ast::InterfaceMember::Embedded(path) => type_path_reference(path, offset, function),
            ast::InterfaceMember::Method(_, signature) => {
                signature_reference(signature, offset, function)
            }
        }),
    }
}

fn type_path_reference<'a>(
    path: &'a ast::Path,
    offset: usize,
    function: Option<CompletionScope<'a>>,
) -> Option<Reference<'a>> {
    let segment = path
        .segments
        .iter()
        .position(|ident| contains(ident.span, offset))?;
    Some(Reference::Name {
        path,
        segment,
        function,
        position: NamePosition::Type,
    })
}

fn signature_reference<'a>(
    signature: &'a ast::TypeSignature,
    offset: usize,
    function: Option<CompletionScope<'a>>,
) -> Option<Reference<'a>> {
    signature
        .params
        .iter()
        .map(|param| &param.ty)
        .chain(&signature.results)
        .find_map(|ty| find_in_type(ty, offset, function))
}

fn resolve_expr_type(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    function: Option<CompletionScope<'_>>,
    expr: &ast::Expr,
    limit: usize,
) -> Option<ast::Type> {
    match expr {
        ast::Expr::Name(path) if path.segments.len() == 1 => {
            type_for_name(package, function, &path.segments[0].name, limit).or_else(|| {
                crate::completion::project_value_type_for_name(
                    project,
                    package,
                    file,
                    &path.segments[0].name,
                    limit,
                )
            })
        }
        ast::Expr::Name(path) if path.segments.len() == 2 => {
            let base = type_for_name(package, function, &path.segments[0].name, limit)?;
            field_type_in_project(project, package, file, &base, &path.segments[1].name, 0)
        }
        ast::Expr::Selector { base, field, .. } => {
            let base = resolve_expr_type(project, package, file, function, base, limit)?;
            field_type_in_project(project, package, file, &base, &field.name, 0)
        }
        ast::Expr::Unary {
            op: ast::UnaryOp::Deref,
            expr,
            ..
        } => match resolve_expr_type(project, package, file, function, expr, limit)? {
            ast::Type::Pointer(inner, _) | ast::Type::RawPointer(inner, _) => Some(*inner),
            _ => None,
        },
        ast::Expr::Index { base, .. } => {
            match resolve_expr_type(project, package, file, function, base, limit)? {
                ast::Type::Array { element, .. }
                | ast::Type::Slice(element, _)
                | ast::Type::Map { value: element, .. } => Some(*element),
                ast::Type::RawPointer(inner, _) => Some(*inner),
                ast::Type::Pointer(inner, _) => match *inner {
                    ast::Type::Array { element, .. } => Some(*element),
                    _ => None,
                },
                _ => None,
            }
        }
        ast::Expr::Cast { ty, .. }
        | ast::Expr::Composite { ty, .. }
        | ast::Expr::MakeSlice { ty, .. } => Some(ty.clone()),
        ast::Expr::Unary {
            op: ast::UnaryOp::AddrOf,
            expr,
            span,
        } => {
            let ty = resolve_expr_type(project, package, file, function, expr, limit)?;
            Some(ast::Type::Pointer(Box::new(ty), *span))
        }
        ast::Expr::SliceRange { base, .. } => {
            resolve_expr_type(project, package, file, function, base, limit)
        }
        ast::Expr::Call { callee, args, .. } => {
            if let Some(base) = crate::completion::append_slice_operand(callee, args) {
                return resolve_expr_type(project, package, file, function, base, limit);
            }
            call_result_type(project, package, file, function, callee, limit)
        }
        _ => None,
    }
}

fn call_result_type(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    function: Option<CompletionScope<'_>>,
    callee: &ast::Expr,
    limit: usize,
) -> Option<ast::Type> {
    let ast::Expr::Name(path) = callee else {
        return None;
    };
    if path.segments.len() == 2 {
        let alias = &path.segments[0];
        let name = &path.segments[1];
        if has_local_binding(function, &alias.name, limit) || !is_exported(&name.name) {
            return None;
        }
        let import_path = import_path_for_alias(file, &alias.name)?;
        let imported = project
            .packages
            .iter()
            .find(|candidate| candidate.logical_path == import_path)?;
        let result = imported.files.iter().find_map(|file| {
            file.decls.iter().find_map(|decl| {
                let ast::TopLevelDecl::Func(decl) = decl else {
                    return None;
                };
                (decl.receiver.is_none() && decl.name.name == name.name)
                    .then(|| decl.signature.results.first().cloned())
                    .flatten()
            })
        })?;
        return Some(qualify_imported_type(result, alias));
    }
    if path.segments.len() != 1 || has_local_binding(function, &path.segments[0].name, limit) {
        return None;
    }
    let result = package.files.iter().find_map(|file| {
        file.decls.iter().find_map(|decl| {
            let ast::TopLevelDecl::Func(decl) = decl else {
                return None;
            };
            (decl.receiver.is_none() && decl.name.name == path.segments[0].name)
                .then(|| decl.signature.results.first().cloned())
                .flatten()
        })
    });
    if result.is_some() || package_declares_value(package, &path.segments[0].name) {
        return result;
    }
    builtin_result_type(&path.segments[0])
}

fn package_declares_value(package: &ast::Package, name: &str) -> bool {
    package.files.iter().any(|file| {
        file.decls.iter().any(|decl| match decl {
            ast::TopLevelDecl::Const(decl) => decl
                .specs
                .iter()
                .any(|spec| spec.names.iter().any(|candidate| candidate.name == name)),
            ast::TopLevelDecl::Var(decl) => decl
                .specs
                .iter()
                .any(|spec| spec.names.iter().any(|candidate| candidate.name == name)),
            ast::TopLevelDecl::Func(decl) => decl.receiver.is_none() && decl.name.name == name,
            ast::TopLevelDecl::Type(_) => false,
            ast::TopLevelDecl::Operator(_) => false,
        })
    })
}

fn builtin_result_type(name: &ast::Ident) -> Option<ast::Type> {
    let primitive = |text: &str| {
        ast::Type::Named(ast::Path {
            segments: vec![ast::Ident {
                name: text.to_string(),
                span: name.span,
            }],
            span: name.span,
        })
    };
    match name.name.as_str() {
        "here" => Some(primitive("string")),
        _ => None,
    }
}

fn qualify_imported_type(ty: ast::Type, alias: &ast::Ident) -> ast::Type {
    match ty {
        ast::Type::Named(path)
            if path.segments.len() == 1
                && matches!(
                    path.segments[0].name.as_str(),
                    "bool"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "i8"
                        | "i16"
                        | "i32"
                        | "f32"
                        | "u64"
                        | "i64"
                        | "f64"
                        | "q16"
                        | "q32"
                        | "string"
                ) =>
        {
            ast::Type::Named(path)
        }
        ast::Type::Named(path) if path.segments.len() == 1 => ast::Type::Named(ast::Path {
            span: path.span,
            segments: vec![alias.clone(), path.segments[0].clone()],
        }),
        ast::Type::Pointer(inner, span) => {
            ast::Type::Pointer(Box::new(qualify_imported_type(*inner, alias)), span)
        }
        ast::Type::RawPointer(inner, span) => {
            ast::Type::RawPointer(Box::new(qualify_imported_type(*inner, alias)), span)
        }
        ast::Type::Map { key, value, span } => ast::Type::Map {
            key: Box::new(qualify_imported_type(*key, alias)),
            value: Box::new(qualify_imported_type(*value, alias)),
            span,
        },
        ast::Type::Slice(element, span) => {
            ast::Type::Slice(Box::new(qualify_imported_type(*element, alias)), span)
        }
        ast::Type::Array { len, element, span } => ast::Type::Array {
            len,
            element: Box::new(qualify_imported_type(*element, alias)),
            span,
        },
        other => other,
    }
}

fn type_for_name(
    package: &ast::Package,
    function: Option<CompletionScope<'_>>,
    name: &str,
    limit: usize,
) -> Option<ast::Type> {
    if has_local_binding(function, name, limit) {
        return local_binding(function, name, limit);
    }
    package.files.iter().find_map(|file| {
        file.decls.iter().find_map(|decl| match decl {
            ast::TopLevelDecl::Var(decl) => decl.specs.iter().find_map(|spec| {
                spec.names
                    .iter()
                    .position(|ident| ident.name == name)
                    .and_then(|index| {
                        declared_type(
                            spec.ty.as_ref(),
                            spec.values.get(index),
                            &VisibleLocals::new(),
                        )
                    })
            }),
            _ => None,
        })
    })
}

fn local_binding(
    function: Option<CompletionScope<'_>>,
    name: &str,
    limit: usize,
) -> Option<ast::Type> {
    visible_locals(function?, limit)
        .remove(name)
        .and_then(|binding| binding.ty)
}

fn local_binding_info(
    function: Option<CompletionScope<'_>>,
    name: &str,
    limit: usize,
) -> Option<LocalBinding> {
    visible_locals(function?, limit).remove(name)
}

fn has_local_binding(function: Option<CompletionScope<'_>>, name: &str, limit: usize) -> bool {
    function.is_some_and(|function| visible_locals(function, limit).contains_key(name))
}

#[derive(Debug, Clone)]
struct LocalBinding {
    ty: Option<ast::Type>,
    declaration: Span,
    scope_depth: usize,
    is_const: bool,
}

#[derive(Clone, Copy)]
enum BindingKind {
    Const,
    Var,
    ShortVar,
}

type VisibleLocals = BTreeMap<String, LocalBinding>;

fn visible_locals(function: CompletionScope<'_>, offset: usize) -> VisibleLocals {
    let mut locals = VisibleLocals::new();
    if let Some(receiver) = function.receiver()
        && receiver.name.name != "_"
    {
        locals.insert(
            receiver.name.name.clone(),
            LocalBinding {
                ty: Some(receiver.ty.clone()),
                declaration: receiver.name.span,
                scope_depth: 0,
                is_const: false,
            },
        );
    }
    for param in function.params() {
        if param.name.name != "_" {
            locals.insert(
                param.name.name.clone(),
                LocalBinding {
                    ty: Some(param.ty.clone()),
                    declaration: param.name.span,
                    scope_depth: 0,
                    is_const: false,
                },
            );
        }
    }
    for (name, ty) in function.named_results() {
        locals.insert(
            name.name.clone(),
            LocalBinding {
                ty: Some(ty.clone()),
                declaration: name.span,
                scope_depth: 0,
                is_const: false,
            },
        );
    }
    collect_visible_in_block(function.body(), offset, 0, &mut locals);
    locals
}

fn collect_visible_in_block(
    block: &ast::Block,
    offset: usize,
    scope_depth: usize,
    locals: &mut VisibleLocals,
) {
    if !contains_offset(block.span, offset) {
        return;
    }
    for stmt in &block.statements {
        let span = stmt_span(stmt);
        if span.start >= offset {
            break;
        }
        if contains_offset(span, offset) {
            collect_visible_in_current_stmt(stmt, offset, scope_depth, locals);
            break;
        }
        add_direct_bindings(stmt, scope_depth, locals, offset);
    }
}

fn collect_visible_in_current_stmt(
    stmt: &ast::Stmt,
    offset: usize,
    scope_depth: usize,
    locals: &mut VisibleLocals,
) {
    match stmt {
        ast::Stmt::Var(_) | ast::Stmt::Const(_) => {
            add_direct_bindings(stmt, scope_depth, locals, offset)
        }
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
            collect_visible_in_block(block, offset, scope_depth + 1, locals)
        }
        ast::Stmt::Defer(stmt) => {
            if let Some(body) = crate::util::deferred_lambda(stmt) {
                collect_visible_in_block(body, offset, scope_depth + 1, locals);
            }
        }
        ast::Stmt::If(stmt) => {
            if let Some(init) = stmt.init.as_deref() {
                if contains_offset(stmt_span(init), offset) {
                    return;
                }
                if stmt_span(init).end <= offset {
                    add_direct_bindings(init, scope_depth + 1, locals, offset);
                }
            }
            if contains_offset(stmt.then_block.span, offset) {
                collect_visible_in_block(&stmt.then_block, offset, scope_depth + 2, locals);
            } else if let Some(other) = stmt.else_branch.as_deref() {
                if contains_offset(stmt_span(other), offset) {
                    collect_visible_in_current_stmt(other, offset, scope_depth + 1, locals);
                }
            }
        }
        ast::Stmt::Switch(stmt) => {
            if let Some(body) = crate::util::switch_body_at(stmt, offset) {
                collect_visible_in_block(body, offset, scope_depth + 1, locals);
            }
        }
        ast::Stmt::For(stmt) => {
            if let ast::ForKind::ThreeClause { init, post, .. } = &stmt.kind {
                if let Some(init) = init.as_deref() {
                    if contains_offset(stmt_span(init), offset) {
                        return;
                    }
                    if stmt_span(init).end <= offset {
                        add_direct_bindings(init, scope_depth + 1, locals, offset);
                    }
                }
                if post
                    .as_deref()
                    .is_some_and(|post| contains_offset(stmt_span(post), offset))
                {
                    return;
                }
            }
            let in_body = contains_offset(stmt.body.span, offset);
            if let ast::ForKind::Iteration { bindings, source } = &stmt.kind
                && (in_body || bindings.iter().any(|name| contains(name.span, offset)))
            {
                let types = known_expr_type(source, locals)
                    .and_then(|ty| crate::util::iteration_binding_types(ty, source.span()));
                for (index, name) in bindings.iter().take(2).enumerate() {
                    let ty = types.as_ref().map(|types| types[index].clone());
                    insert_binding(locals, name, ty, scope_depth + 2, BindingKind::Var);
                }
            }
            if in_body {
                collect_visible_in_block(&stmt.body, offset, scope_depth + 2, locals);
            }
        }
        _ => {}
    }
}

fn add_direct_bindings(
    stmt: &ast::Stmt,
    scope_depth: usize,
    locals: &mut VisibleLocals,
    offset: usize,
) {
    match stmt {
        ast::Stmt::Const(decl) => {
            for spec in &decl.specs {
                if spec.span.end > offset {
                    break;
                }
                for (index, name) in spec.names.iter().enumerate() {
                    let ty = declared_type(spec.ty.as_ref(), spec.values.get(index), locals);
                    insert_binding(locals, name, ty, scope_depth, BindingKind::Const);
                }
            }
        }
        ast::Stmt::Var(decl) => {
            for spec in &decl.specs {
                if spec.span.end > offset {
                    break;
                }
                for (index, name) in spec.names.iter().enumerate() {
                    let ty = declared_type(spec.ty.as_ref(), spec.values.get(index), locals);
                    insert_binding(locals, name, ty, scope_depth, BindingKind::Var);
                }
            }
        }
        ast::Stmt::ShortVar(decl) => {
            for (index, name) in decl.names.iter().enumerate() {
                let ty = decl
                    .values
                    .get(index)
                    .and_then(|value| known_expr_type(value, locals));
                insert_binding(locals, name, ty, scope_depth, BindingKind::ShortVar);
            }
        }
        _ => {}
    }
}

fn declared_type(
    ty: Option<&ast::Type>,
    value: Option<&ast::Expr>,
    locals: &VisibleLocals,
) -> Option<ast::Type> {
    ty.cloned()
        .or_else(|| value.and_then(|value| known_expr_type(value, locals)))
}

fn known_expr_type(expr: &ast::Expr, locals: &VisibleLocals) -> Option<ast::Type> {
    match expr {
        ast::Expr::Cast { ty, .. }
        | ast::Expr::Composite { ty, .. }
        | ast::Expr::MakeSlice { ty, .. } => Some(ty.clone()),
        ast::Expr::Unary {
            op: ast::UnaryOp::AddrOf,
            expr,
            span,
        } => Some(ast::Type::Pointer(
            Box::new(known_expr_type(expr, locals)?),
            *span,
        )),
        ast::Expr::Name(path) if path.segments.len() == 1 => locals
            .get(&path.segments[0].name)
            .and_then(|binding| binding.ty.clone()),
        _ => None,
    }
}

fn insert_binding(
    locals: &mut VisibleLocals,
    name: &ast::Ident,
    ty: Option<ast::Type>,
    scope_depth: usize,
    kind: BindingKind,
) {
    if name.name != "_" {
        if matches!(kind, BindingKind::ShortVar)
            && locals
                .get(&name.name)
                .is_some_and(|binding| binding.scope_depth == scope_depth)
        {
            return;
        }
        locals.insert(
            name.name.clone(),
            LocalBinding {
                ty,
                declaration: name.span,
                scope_depth,
                is_const: matches!(kind, BindingKind::Const),
            },
        );
    }
}

fn contains_offset(span: Span, offset: usize) -> bool {
    span.start <= offset && offset <= span.end
}

fn resolve_field(package: &ast::Package, ty: &ast::Type, name: &str, depth: usize) -> Option<Span> {
    if depth > 16 {
        return None;
    }
    match ty {
        ast::Type::Pointer(inner, _) => resolve_field(package, inner, name, depth + 1),
        ast::Type::Struct { fields, .. } => fields
            .iter()
            .find(|field| field.name.name == name)
            .map(|field| field.name.span),
        ast::Type::Named(path) if path.segments.len() == 1 => {
            find_type(package, &path.segments[0].name)
                .and_then(|ty| resolve_field(package, ty, name, depth + 1))
        }
        _ => None,
    }
}

fn field_type_in_project(
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    ty: &ast::Type,
    name: &str,
    depth: usize,
) -> Option<ast::Type> {
    if depth > 16 {
        return None;
    }
    match ty {
        ast::Type::Pointer(inner, _) => {
            field_type_in_project(project, package, file, inner, name, depth + 1)
        }
        ast::Type::Struct { fields, .. } => fields
            .iter()
            .find(|field| field.name.name == name)
            .map(|field| field.ty.clone()),
        ast::Type::Named(path) if path.segments.len() == 1 => {
            find_type(package, &path.segments[0].name)
                .and_then(|ty| field_type_in_project(project, package, file, ty, name, depth + 1))
        }
        ast::Type::Named(path) if path.segments.len() == 2 => {
            let import_path = import_path_for_alias(file, &path.segments[0].name)?;
            let imported = project
                .packages
                .iter()
                .find(|candidate| candidate.logical_path == import_path)?;
            let imported_ty = find_type(imported, &path.segments[1].name)?;
            // Once the qualified type is entered, its unqualified nested types belong to the
            // imported package. Any file in that package carries the relevant imports.
            let imported_file = imported.files.first()?;
            let ty = field_type_in_project(
                project,
                imported,
                imported_file,
                imported_ty,
                name,
                depth + 1,
            )?;
            Some(qualify_imported_type(ty, &path.segments[0]))
        }
        _ => None,
    }
}

fn find_type<'a>(package: &'a ast::Package, name: &str) -> Option<&'a ast::Type> {
    package.files.iter().find_map(|file| {
        file.decls.iter().find_map(|decl| {
            let ast::TopLevelDecl::Type(decl) = decl else {
                return None;
            };
            decl.specs
                .iter()
                .find(|spec| spec.name.name == name)
                .map(|spec| &spec.ty)
        })
    })
}

fn import_path_for_alias<'a>(file: &'a ast::File, alias: &str) -> Option<&'a str> {
    file.imports.iter().find_map(|import| {
        let path = import.path.trim_matches('"');
        let import_name = import
            .alias
            .as_ref()
            .map(|name| name.name.as_str())
            .or_else(|| path.rsplit('/').next());
        (import_name == Some(alias)).then_some(path)
    })
}

fn is_exported(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
}

fn contains(span: Span, offset: usize) -> bool {
    span.start <= offset && offset < span.end
}

fn stmt_span(stmt: &ast::Stmt) -> Span {
    match stmt {
        ast::Stmt::InlineAssembly(statement) => statement.span,
        ast::Stmt::Const(decl) => decl.span,
        ast::Stmt::Var(decl) => decl.span,
        ast::Stmt::ShortVar(decl) => decl.span,
        ast::Stmt::Assign(stmt) => stmt.span,
        ast::Stmt::Expr(stmt) => stmt.span,
        ast::Stmt::Return(stmt) => stmt.span,
        ast::Stmt::Defer(stmt) => stmt.span,
        ast::Stmt::Trap { span, .. } => *span,
        ast::Stmt::Break(span) | ast::Stmt::Continue(span) | ast::Stmt::Fallthrough(span) => *span,
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => block.span,
        ast::Stmt::If(stmt) => stmt.span,
        ast::Stmt::For(stmt) => stmt.span,
        ast::Stmt::Switch(stmt) => stmt.span,
    }
}
