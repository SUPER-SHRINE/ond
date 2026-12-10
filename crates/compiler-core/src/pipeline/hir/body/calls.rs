//! Function references, call checking and multiple-result contexts.
use super::BodyLowerer;
use crate::{
    diagnostic::Diagnostics,
    ir::{ast, hir},
    project::PackageId,
    semantic::{TypeId, TypeKind},
    source::Span,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ResolvedMethodCandidate {
    pub(super) package_id: PackageId,
    pub(super) signature: hir::Signature,
    pub(super) symbol: String,
}

impl BodyLowerer<'_> {
    pub(super) fn unique_operator_parameter_types(
        &mut self,
        name: ast::OperatorName,
        receiver: &hir::Expr,
        known: &[Option<TypeId>],
        span: Span,
    ) -> Option<Vec<TypeId>> {
        let declarations = self.operator_declarations(name, receiver.ty, known.len(), span);
        for receiver in self.operator_receivers(receiver) {
            let mut actual = known.to_vec();
            actual[0] = Some(receiver.ty);
            for (package_id, _, _, declaration) in &declarations {
                if let Some((signature, _)) =
                    self.resolve_operator_candidate(*package_id, declaration, &actual)
                {
                    return Some(
                        signature
                            .parameters
                            .iter()
                            .map(|parameter| parameter.ty)
                            .collect(),
                    );
                }
            }
        }
        None
    }

    fn operator_receivers(&mut self, receiver: &hir::Expr) -> Vec<hir::Expr> {
        let mut receivers = vec![receiver.clone()];
        if self.addressable(receiver) && !self.is_raw_place(receiver) {
            let pointer = self.types.pointer(receiver.ty, receiver.span);
            receivers.push(hir::Expr {
                kind: hir::ExprKind::AddressOf(Box::new(receiver.clone())),
                ty: pointer,
                span: receiver.span,
            });
        }
        if let Some(TypeKind::Pointer(pointee)) = self.types.kind(receiver.ty) {
            receivers.push(hir::Expr {
                kind: hir::ExprKind::Dereference(Box::new(receiver.clone())),
                ty: *pointee,
                span: receiver.span,
            });
        }
        receivers
    }

    pub(super) fn matching_operator_call(
        &mut self,
        name: ast::OperatorName,
        arguments: Vec<hir::Expr>,
        span: Span,
    ) -> Option<Option<hir::Call>> {
        let Some(receiver) = arguments.first() else {
            return Some(None);
        };
        let declarations = self.operator_declarations(name, receiver.ty, arguments.len(), span);
        for receiver in self.operator_receivers(receiver) {
            let mut actual_arguments = arguments.clone();
            actual_arguments[0] = receiver;
            let known = actual_arguments
                .iter()
                .map(|argument| Some(argument.ty))
                .collect::<Vec<_>>();
            for (package_id, logical_path, declaration_index, declaration) in &declarations {
                let Some((signature, type_arguments)) =
                    self.resolve_operator_candidate(*package_id, declaration, &known)
                else {
                    continue;
                };
                let parameters = signature
                    .parameters
                    .iter()
                    .map(|parameter| parameter.ty)
                    .collect::<Vec<_>>();
                if parameters
                    != actual_arguments
                        .iter()
                        .map(|argument| argument.ty)
                        .collect::<Vec<_>>()
                {
                    continue;
                }
                let function_type = signature.function_type();
                let ty = self.types.function(function_type.clone(), span);
                let symbol = if let Some(type_arguments) = type_arguments {
                    let symbol = super::super::canonical_generic_operator_symbol(
                        logical_path,
                        name,
                        &parameters,
                        &type_arguments,
                        self.types,
                        self.universe,
                    );
                    self.universe
                        .iter()
                        .find(|p| p.id == *package_id)
                        .expect("operator owner must exist")
                        .specializations
                        .borrow_mut()
                        .insert(
                            symbol.clone(),
                            super::super::types::GenericSpecialization::Operator {
                                declaration: *declaration_index,
                                arguments: type_arguments,
                            },
                        );
                    self.record_generic_request(&symbol, span);
                    symbol
                } else {
                    super::super::canonical_operator_symbol(
                        logical_path,
                        name,
                        &parameters,
                        self.types,
                        self.universe,
                    )
                };
                self.record_generation_type(actual_arguments[0].ty);
                return Some(Some(hir::Call {
                    callee: Box::new(hir::Expr {
                        kind: hir::ExprKind::Function(symbol),
                        ty,
                        span,
                    }),
                    signature: function_type,
                    arguments: actual_arguments,
                    span,
                }));
            }
        }
        Some(None)
    }

    fn operator_declarations(
        &self,
        name: ast::OperatorName,
        receiver: TypeId,
        arity: usize,
        span: Span,
    ) -> Vec<(PackageId, String, usize, ast::OperatorDecl)> {
        if matches!(name, ast::OperatorName::Index | ast::OperatorName::IndexSet)
            && self.types.is_raw_pointer(receiver)
        {
            return Vec::new();
        }
        let mut base = receiver;
        while self.types.generic_instance(base).is_none()
            && self
                .types
                .get(base)
                .and_then(|ty| ty.name.as_ref())
                .is_none()
        {
            let Some(TypeKind::Pointer(pointee)) = self.types.kind(base) else {
                return Vec::new();
            };
            base = *pointee;
        }
        let declaration = self
            .types
            .generic_instance(base)
            .map(|instance| instance.declaration.clone())
            .or_else(|| self.types.get(base)?.name.clone());
        let Some(declaration) = declaration else {
            return Vec::new();
        };
        let Some((package_path, receiver_name)) = declaration.rsplit_once('.') else {
            return Vec::new();
        };
        let package_path = if matches!(package_path, "" | "main") {
            "."
        } else {
            package_path
        };
        self.universe
            .iter()
            .filter(|package| package.logical_path == package_path)
            .flat_map(|package| {
                package
                    .operators
                    .iter()
                    .enumerate()
                    .filter(move |(_, operator)| {
                        (package.visible_from(operator.span, span)
                            || package
                                .declarations
                                .get(receiver_name)
                                .is_some_and(|declaration| {
                                    !package.visible_from(declaration.span, span)
                                }))
                            && operator.name == name
                            && operator.signature.params.len() == arity
                            && operator
                                .signature
                                .params
                                .first()
                                .and_then(super::super::types::method_receiver_name)
                                .is_some_and(|(candidate, _)| candidate == receiver_name)
                    })
                    .map(move |(index, operator)| {
                        (
                            package.id,
                            package.logical_path.clone(),
                            index,
                            operator.clone(),
                        )
                    })
            })
            .collect()
    }

    fn resolve_operator_candidate(
        &mut self,
        package_id: PackageId,
        declaration: &ast::OperatorDecl,
        known: &[Option<TypeId>],
    ) -> Option<(hir::Signature, Option<Vec<TypeId>>)> {
        if declaration.signature.params.len() != known.len() {
            return None;
        }
        let type_arguments = if declaration.type_params.is_empty() {
            None
        } else {
            let mut bindings = BTreeMap::new();
            let parameter_names = declaration
                .type_params
                .iter()
                .map(|parameter| parameter.name.as_str())
                .collect::<BTreeSet<_>>();
            let actual = known[0]?;
            if !self.infer_operator_type_pattern(
                package_id,
                &declaration.signature.params[0].ty,
                actual,
                &parameter_names,
                &mut bindings,
            ) {
                return None;
            }
            let arguments = declaration
                .type_params
                .iter()
                .map(|parameter| bindings.get(&parameter.name).copied())
                .collect::<Option<Vec<_>>>()?;
            Some(arguments)
        };
        let source_signature = type_arguments.as_ref().map_or_else(
            || declaration.signature.clone(),
            |arguments| {
                super::super::types::substitute_signature(
                    &declaration.signature,
                    &declaration.type_params,
                    arguments,
                )
            },
        );
        let mut diagnostics = Diagnostics::new();
        // Candidate resolution can fall back to a builtin. A selected generic
        // operator is checked when its specialization is lowered.
        let signature = self.types.without_struct_layout_sites(|types| {
            super::super::types::resolve_signature(
                package_id,
                &source_signature,
                self.universe,
                types,
                &mut diagnostics,
            )
        })?;
        let parameters = signature
            .parameters
            .iter()
            .map(|parameter| parameter.ty)
            .collect::<Vec<_>>();
        if known
            .iter()
            .zip(&parameters)
            .any(|(known, actual)| known.is_some_and(|known| known != *actual))
        {
            return None;
        }
        Some((signature, type_arguments))
    }

    fn infer_operator_type_pattern(
        &self,
        package_id: PackageId,
        pattern: &ast::Type,
        actual: TypeId,
        parameters: &BTreeSet<&str>,
        bindings: &mut BTreeMap<String, TypeId>,
    ) -> bool {
        match pattern {
            ast::Type::Named(path) if matches!(path.segments.as_slice(), [name] if parameters.contains(name.name.as_str())) =>
            {
                let name = &path.segments[0].name;
                bindings.get(name).is_none_or(|bound| *bound == actual) && {
                    bindings.insert(name.clone(), actual);
                    true
                }
            }
            ast::Type::Pointer(inner, _) | ast::Type::RawPointer(inner, _) => {
                let pointee = match (pattern, self.types.kind(actual)) {
                    (ast::Type::Pointer(..), Some(TypeKind::Pointer(pointee)))
                    | (ast::Type::RawPointer(..), Some(TypeKind::RawPointer(pointee))) => *pointee,
                    _ => return false,
                };
                self.infer_operator_type_pattern(package_id, inner, pointee, parameters, bindings)
            }
            ast::Type::Apply {
                base, arguments, ..
            } => {
                let Some(instance) = self.types.generic_instance(actual) else {
                    return false;
                };
                let declaration = instance.declaration.clone();
                let actual_arguments = instance.arguments.clone();
                if self
                    .operator_pattern_declaration(package_id, base)
                    .as_deref()
                    != Some(declaration.as_str())
                    || arguments.len() != actual_arguments.len()
                {
                    return false;
                }
                arguments
                    .iter()
                    .zip(actual_arguments)
                    .all(|(pattern, actual)| {
                        self.infer_operator_type_pattern(
                            package_id, pattern, actual, parameters, bindings,
                        )
                    })
            }
            _ => false,
        }
    }

    fn operator_pattern_declaration(
        &self,
        package_id: PackageId,
        base: &ast::Path,
    ) -> Option<String> {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == package_id)?;
        let [name] = base.segments.as_slice() else {
            return None;
        };
        Some(format!("{}.{}", package.logical_path, name.name))
    }

    pub(super) fn function_value(
        &mut self,
        package_id: PackageId,
        name: &str,
        span: Span,
    ) -> Option<hir::Expr> {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == package_id)?;
        let source = package.functions.get(name)?.clone();
        if !package.visible_from(source.span, span) {
            return self.fail(span, package.visibility_error("function", name));
        }
        let symbol = super::super::canonical_symbol_name(&package.logical_path, name);
        let mut diagnostics = Diagnostics::new();
        let signature = super::super::types::resolve_signature(
            package_id,
            &source,
            self.universe,
            self.types,
            &mut diagnostics,
        );
        if let Some(diagnostic) = diagnostics.into_vec().into_iter().next() {
            self.failure = Some(diagnostic);
            return None;
        }
        let ty = self
            .types
            .intern(TypeKind::Function(signature?.function_type()), span);
        Some(hir::Expr {
            kind: hir::ExprKind::Function(symbol),
            ty,
            span,
        })
    }

    pub(super) fn lower_call(&mut self, source: &ast::Expr) -> Option<hir::Call> {
        let call = self.lower_call_inner(source)?;
        for ty in call
            .signature
            .parameters
            .iter()
            .chain(&call.signature.returns)
        {
            self.record_generation_type(*ty);
        }
        Some(call)
    }

    fn lower_call_inner(&mut self, source: &ast::Expr) -> Option<hir::Call> {
        let ast::Expr::Call { callee, args, span } = source else {
            return None;
        };
        if let ast::Expr::TypeApply {
            base,
            arguments,
            index_fallback,
            span: application_span,
        } = callee.as_ref()
        {
            let ast::Expr::Name(path) = base.as_ref() else {
                return self.fail(*span, "type arguments require a named function");
            };
            if matches!(path.segments.as_slice(), [name] if name.name == "alloc") {
                if arguments.len() != 1 {
                    return self.fail(*span, "alloc expects 1 type argument");
                }
                let element = self.resolve_type(&arguments[0])?;
                return self.lower_typed_alloc(element, args, *span);
            }
            if self.generic_function_exists(path) {
                return self.lower_generic_function_call(path, arguments, args, *span);
            }
            // `values[index]()` and `Function[Type]()` have the same token
            // shape.  The parser preserves the latter form; when the name is
            // not a generic function, call the indexed function value.
            if let [index] = arguments.as_slice()
                && let Some(index) = index_fallback
                    .as_deref()
                    .cloned()
                    .or_else(|| super::expressions::type_argument_index(index))
            {
                let indexed_call = ast::Expr::Call {
                    callee: Box::new(ast::Expr::Index {
                        base: base.clone(),
                        index: Box::new(index),
                        type_fallback: None,
                        span: *application_span,
                    }),
                    args: args.clone(),
                    span: *span,
                };
                return self.lower_call(&indexed_call);
            }
            return self.fail(*span, "type arguments require a generic function");
        }
        if let Some(name @ ("alloc" | "free")) = self.builtin_name(source) {
            if name == "alloc" {
                return self.fail(*span, "alloc requires a type argument: alloc[T](count)");
            }
            return self.lower_intrinsic(name, args, *span);
        }
        match callee.as_ref() {
            ast::Expr::Selector { base, field, .. } => {
                if let Some(call) = self.lower_method_call(base, &field.name, args, *span) {
                    return call;
                }
            }
            ast::Expr::Name(path)
                if path.segments.len() >= 2 && self.path_starts_with_value(path) =>
            {
                let base = ast::Expr::Name(ast::Path {
                    segments: path.segments[..path.segments.len() - 1].to_vec(),
                    span: path.span,
                });
                let name = &path.segments.last()?.name;
                if let Some(call) = self.lower_method_call(&base, name, args, *span) {
                    return call;
                }
            }
            _ => {}
        }
        let callee = self.lower_value(callee, None)?;
        let Some(TypeKind::Function(signature)) = self.types.underlying_kind(callee.ty) else {
            return self.fail(callee.span, "called expression is not a function");
        };
        let signature = signature.clone();
        if args.len() != signature.parameters.len() {
            return self.fail(
                *span,
                format!(
                    "function expects {} arguments, found {}",
                    signature.parameters.len(),
                    args.len()
                ),
            );
        }
        let mut arguments = Vec::new();
        for (index, (argument, ty)) in args.iter().zip(&signature.parameters).enumerate() {
            let Some(value) = self.lower_value(argument, Some(*ty)) else {
                if let Some(diagnostic) = &mut self.failure {
                    diagnostic.message = format!(
                        "argument {} type mismatch or invalid expression: {}",
                        index + 1,
                        diagnostic.message
                    );
                }
                return None;
            };
            arguments.push(value);
        }
        Some(hir::Call {
            callee: Box::new(callee),
            signature,
            arguments,
            span: *span,
        })
    }

    fn lower_generic_function_call(
        &mut self,
        path: &ast::Path,
        type_arguments: &[ast::Type],
        arguments: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Call> {
        self.generic_function_application(path, type_arguments, Some(arguments), span)
    }

    pub(super) fn lower_generic_function_value(
        &mut self,
        source: &ast::Expr,
        type_arguments: &[ast::Type],
        span: Span,
    ) -> Option<Option<hir::Expr>> {
        let path = match source {
            ast::Expr::Name(path) => path.clone(),
            ast::Expr::Selector { base, field, .. } => {
                let ast::Expr::Name(path) = base.as_ref() else {
                    return Some(None);
                };
                let mut path = path.clone();
                path.segments.push(field.clone());
                path
            }
            _ => return Some(None),
        };
        if !self.generic_function_exists(&path) {
            return Some(None);
        }
        let call = self.generic_function_application(&path, type_arguments, None, span)?;
        Some(Some(*call.callee))
    }

    fn generic_function_application(
        &mut self,
        path: &ast::Path,
        type_arguments: &[ast::Type],
        arguments: Option<&[ast::Expr]>,
        span: Span,
    ) -> Option<hir::Call> {
        let (package_id, logical_path, declaration) = match path.segments.as_slice() {
            [name] => {
                let package = self
                    .universe
                    .iter()
                    .find(|package| package.id == self.package_id)?;
                let declaration = package.generic_functions.get(&name.name)?.clone();
                if !package.visible_from(declaration.span, span) {
                    return self.fail(span, package.visibility_error("function", &name.name));
                }
                (package.id, package.logical_path.clone(), declaration)
            }
            [qualifier, name] => {
                if !name
                    .name
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_uppercase)
                {
                    return self.fail(span, format!("function `{}` is not exported", name.name));
                }
                let package_id = self.imported_package(&qualifier.name, path.span)?;
                let package = self
                    .universe
                    .iter()
                    .find(|package| package.id == package_id)?;
                let declaration = package.generic_functions.get(&name.name)?.clone();
                if !package.visible_from(declaration.span, span) {
                    return self.fail(span, package.visibility_error("function", &name.name));
                }
                (package.id, package.logical_path.clone(), declaration)
            }
            _ => return self.fail(span, "invalid generic function name"),
        };
        if declaration.type_params.len() != type_arguments.len() {
            return self.fail(
                span,
                format!(
                    "generic function `{}` expects {} type arguments, got {}",
                    declaration.name.name,
                    declaration.type_params.len(),
                    type_arguments.len()
                ),
            );
        }
        let concrete_types = type_arguments
            .iter()
            .map(|argument| self.resolve_type(argument))
            .collect::<Option<Vec<_>>>()?;
        let source_signature = super::super::types::substitute_signature(
            &declaration.signature,
            &declaration.type_params,
            &concrete_types,
        );
        let mut diagnostics = Diagnostics::new();
        let signature = self.types.without_struct_layout_sites(|types| {
            super::super::types::resolve_signature(
                package_id,
                &source_signature,
                self.universe,
                types,
                &mut diagnostics,
            )
        });
        if let Some(diagnostic) = diagnostics.into_vec().into_iter().next() {
            self.failure = Some(diagnostic);
            return None;
        }
        let signature = signature?;
        let symbol = super::super::canonical_generic_symbol(
            &logical_path,
            &declaration.name.name,
            &concrete_types,
            self.types,
            self.universe,
        );
        self.universe
            .iter()
            .find(|package| package.id == package_id)?
            .specializations
            .borrow_mut()
            .insert(
                symbol.clone(),
                super::super::types::GenericSpecialization::Function {
                    name: declaration.name.name.clone(),
                    arguments: concrete_types,
                },
            );
        self.record_generic_request(&symbol, span);
        if let Some(arguments) = arguments
            && arguments.len() != signature.parameters.len()
        {
            return self.fail(
                span,
                format!(
                    "function expects {} arguments, found {}",
                    signature.parameters.len(),
                    arguments.len()
                ),
            );
        }
        let mut lowered = Vec::new();
        for (index, (argument, parameter)) in arguments
            .unwrap_or_default()
            .iter()
            .zip(&signature.parameters)
            .enumerate()
        {
            let Some(value) = self.lower_value(argument, Some(parameter.ty)) else {
                if let Some(diagnostic) = &mut self.failure {
                    diagnostic.message = format!(
                        "argument {} type mismatch or invalid expression: {}",
                        index + 1,
                        diagnostic.message
                    );
                }
                return None;
            };
            lowered.push(value);
        }
        let function_type = signature.function_type();
        let function_ty = self.types.function(function_type.clone(), span);
        self.record_generation_type(function_ty);
        Some(hir::Call {
            callee: Box::new(hir::Expr {
                kind: hir::ExprKind::Function(symbol),
                ty: function_ty,
                span,
            }),
            signature: function_type,
            arguments: lowered,
            span,
        })
    }

    fn generic_function_exists(&self, path: &ast::Path) -> bool {
        if path.segments.first().is_some_and(|first| {
            self.names.contains_key(&first.name) || self.constants.contains_key(&first.name)
        }) {
            return false;
        }
        match path.segments.as_slice() {
            [name] => {
                if self.names.contains_key(&name.name) || self.constants.contains_key(&name.name) {
                    return false;
                }
                self.universe
                    .iter()
                    .find(|package| package.id == self.package_id)
                    .is_some_and(|package| {
                        package
                            .generic_functions
                            .get(&name.name)
                            .is_some_and(|function| package.visible_from(function.span, path.span))
                    })
            }
            [qualifier, name] => self
                .universe
                .iter()
                .find(|package| package.id == self.package_id)
                .and_then(|package| package.import_from(&qualifier.name, path.span))
                .and_then(|package_id| {
                    self.universe
                        .iter()
                        .find(|package| package.id == package_id)
                })
                .is_some_and(|package| {
                    package
                        .generic_functions
                        .get(&name.name)
                        .is_some_and(|function| package.visible_from(function.span, path.span))
                }),
            _ => false,
        }
    }

    fn path_starts_with_value(&self, path: &ast::Path) -> bool {
        let Some(first) = path.segments.first() else {
            return false;
        };
        self.names.contains_key(&first.name)
            || self.constants.contains_key(&first.name)
            || self
                .universe
                .iter()
                .find(|package| package.id == self.package_id)
                .is_some_and(|package| package.value_visible_from(&first.name, path.span))
    }

    fn lower_method_call(
        &mut self,
        base: &ast::Expr,
        name: &str,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<Option<hir::Call>> {
        let candidates = self
            .universe
            .iter()
            .flat_map(|package| {
                package
                    .methods
                    .iter()
                    .enumerate()
                    .filter(move |(_, method)| method.name.name == name)
                    .map(move |(index, method)| (package.id, index, method.clone()))
            })
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            return None;
        }

        let receiver = match self.lower_value(base, None) {
            Some(receiver) => receiver,
            None => return Some(None),
        };
        let mut matched = None;
        for (package_id, declaration_index, method) in &candidates {
            if let Some(candidate) = self.resolve_method_candidate(
                *package_id,
                *declaration_index,
                method,
                receiver.ty,
                span,
            ) {
                matched = Some((candidate, receiver.clone()));
                break;
            }
        }
        if matched.is_none() {
            for address in [true, false] {
                for (package_id, declaration_index, method) in &candidates {
                    if let Some(candidate) = self.resolve_implicit_method_call_candidate(
                        *package_id,
                        *declaration_index,
                        method,
                        &receiver,
                        address,
                        span,
                    ) {
                        matched = Some(candidate);
                        break;
                    }
                }
                if matched.is_some() {
                    break;
                }
            }
        }
        let (candidate, receiver) = matched?;
        self.record_generation_type(receiver.ty);
        let signature = candidate.signature;
        if candidate.package_id != self.package_id
            && !name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        {
            return Some(self.fail(span, format!("method `{name}` is not exported")));
        }
        let expected = &signature.parameters[1..];
        if args.len() != expected.len() {
            return Some(self.fail(
                span,
                format!(
                    "method expects {} arguments, found {}",
                    expected.len(),
                    args.len()
                ),
            ));
        }
        let mut arguments = vec![receiver];
        for (index, (argument, parameter)) in args.iter().zip(expected).enumerate() {
            let Some(value) = self.lower_value(argument, Some(parameter.ty)) else {
                if let Some(diagnostic) = &mut self.failure {
                    diagnostic.message = format!(
                        "argument {} type mismatch or invalid expression: {}",
                        index + 1,
                        diagnostic.message
                    );
                }
                return Some(None);
            };
            arguments.push(value);
        }
        let function_type = signature.function_type();
        let function_ty = self
            .types
            .intern(TypeKind::Function(function_type.clone()), span);
        let bound_ty = self.types.function(
            crate::semantic::FunctionType {
                parameters: function_type.parameters.iter().skip(1).copied().collect(),
                returns: function_type.returns.clone(),
            },
            span,
        );
        self.record_generation_type(bound_ty);
        let callee = hir::Expr {
            kind: hir::ExprKind::Function(candidate.symbol),
            ty: function_ty,
            span,
        };
        Some(Some(hir::Call {
            callee: Box::new(callee),
            signature: function_type,
            arguments,
            span,
        }))
    }

    fn resolve_implicit_method_call_candidate(
        &mut self,
        package_id: PackageId,
        declaration_index: usize,
        method: &ast::FuncDecl,
        receiver: &hir::Expr,
        address: bool,
        span: Span,
    ) -> Option<(ResolvedMethodCandidate, hir::Expr)> {
        if !address
            && let Some(TypeKind::Pointer(pointee)) = self.types.underlying_kind(receiver.ty)
        {
            let pointee = *pointee;
            if let Some(candidate) =
                self.resolve_method_candidate(package_id, declaration_index, method, pointee, span)
            {
                return Some((
                    candidate,
                    hir::Expr {
                        kind: hir::ExprKind::Dereference(Box::new(receiver.clone())),
                        ty: pointee,
                        span: receiver.span,
                    },
                ));
            }
        }
        if !address || !self.addressable(receiver) || self.is_raw_place(receiver) {
            return None;
        }
        let pointer = self.types.pointer(receiver.ty, receiver.span);
        let candidate =
            self.resolve_method_candidate(package_id, declaration_index, method, pointer, span)?;
        Some((
            candidate,
            hir::Expr {
                kind: hir::ExprKind::AddressOf(Box::new(receiver.clone())),
                ty: pointer,
                span: receiver.span,
            },
        ))
    }

    pub(super) fn resolve_method_candidate(
        &mut self,
        package_id: PackageId,
        declaration_index: usize,
        method: &ast::FuncDecl,
        actual_receiver: TypeId,
        caller: Span,
    ) -> Option<ResolvedMethodCandidate> {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == package_id)?;
        let receiver = method.receiver.as_ref()?;
        let (receiver_name, _) = super::super::types::method_receiver_name(receiver)?;
        let receiver_name = receiver_name.to_string();
        let logical_path = package.logical_path.clone();
        let declaration = package.declarations.get(&receiver_name)?;
        // A role-limited receiver can reach a generic template through a type argument.
        // Dependent dispatch retains that receiver declaration's role context.
        if !package.visible_from(method.span, caller)
            && package.visible_from(declaration.span, caller)
        {
            return None;
        }
        let (receiver_source, signature_source, symbol) = if declaration.type_params.is_empty() {
            (
                (**receiver).clone(),
                method.signature.clone(),
                super::super::canonical_method_symbol(
                    &logical_path,
                    &receiver_name,
                    &method.name.name,
                ),
            )
        } else {
            let generic = super::super::types::generic_method_receiver(receiver)?;
            let applied_receiver = if generic.pointer {
                match self.types.kind(actual_receiver) {
                    Some(TypeKind::Pointer(pointee)) => *pointee,
                    _ => return None,
                }
            } else {
                actual_receiver
            };
            let instance = self.types.generic_instance(applied_receiver)?;
            if instance.declaration != format!("{}.{}", logical_path, receiver_name)
                || instance.arguments.len() != generic.parameters.len()
            {
                return None;
            }
            let arguments = instance.arguments.clone();
            let substitutions = generic
                .parameters
                .iter()
                .map(|parameter| parameter.name.as_str())
                .zip(arguments.iter().copied())
                .collect();
            let symbol = super::super::canonical_generic_method_symbol(
                &logical_path,
                &receiver_name,
                &method.name.name,
                &arguments,
                self.types,
                self.universe,
            );
            package.specializations.borrow_mut().insert(
                symbol.clone(),
                super::super::types::GenericSpecialization::Method {
                    declaration: declaration_index,
                    arguments: arguments.clone(),
                },
            );
            (
                ast::Field {
                    name: receiver.name.clone(),
                    ty: super::super::types::substitute_type(&receiver.ty, &substitutions),
                    span: receiver.span,
                },
                super::super::types::substitute_signature(
                    &method.signature,
                    &generic.parameters,
                    &arguments,
                ),
                symbol,
            )
        };
        let mut diagnostics = Diagnostics::new();
        let mut resolve_signature = |types: &mut crate::semantic::TypeTable| {
            super::super::types::resolve_method_signature(
                package_id,
                &receiver_source,
                &signature_source,
                self.universe,
                types,
                &mut diagnostics,
            )
        };
        let signature = if declaration.type_params.is_empty() {
            resolve_signature(self.types)
        } else {
            self.types.without_struct_layout_sites(resolve_signature)
        }?;
        if signature.parameters.first().map(|parameter| parameter.ty) != Some(actual_receiver) {
            return None;
        }
        if package.specializations.borrow().contains_key(&symbol) {
            self.record_generic_request(&symbol, caller);
        }
        Some(ResolvedMethodCandidate {
            package_id,
            signature,
            symbol,
        })
    }

    /// Only a sole call can expand into several results. All other expressions
    /// occupy exactly one slot, preserving left-to-right evaluation order.
    pub(super) fn lower_values(
        &mut self,
        source: &[ast::Expr],
        expected: &[Option<TypeId>],
        span: Span,
        context: &str,
    ) -> Option<hir::ValueList> {
        if let [call @ ast::Expr::Call { .. }] = source {
            if !self.value_builtin(call) {
                let call = self.lower_call(call)?;
                if call.signature.returns.len() != expected.len() {
                    return self.fail(
                        span,
                        format!(
                            "{context} value count mismatch: expected {}, found {}",
                            expected.len(),
                            call.signature.returns.len()
                        ),
                    );
                }
                for (index, (actual, expected)) in
                    call.signature.returns.iter().zip(expected).enumerate()
                {
                    if let Some(expected) = expected
                        && expected != actual
                    {
                        let expected_name = self.types.display(*expected).to_string();
                        let actual_name = self.types.display(*actual).to_string();
                        return self.fail(
                            span,
                            format!(
                                "{context} value {} type mismatch: expected `{expected_name}`, found `{actual_name}`",
                                index + 1
                            ),
                        );
                    }
                }
                return Some(hir::ValueList::Call(call));
            }
        }
        if source.len() != expected.len() {
            return self.fail(
                span,
                format!(
                    "{context} value count mismatch: expected {}, found {}",
                    expected.len(),
                    source.len()
                ),
            );
        }
        let previous_context = self.value_context.replace(context.to_string());
        let values = source
            .iter()
            .zip(expected)
            .map(|(value, ty)| self.lower_value(value, *ty))
            .collect::<Option<Vec<_>>>();
        self.value_context = previous_context;
        let values = values?;
        Some(hir::ValueList::Expressions(values))
    }
}
