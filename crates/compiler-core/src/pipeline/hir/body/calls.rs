//! Function references, call checking and multiple-result contexts.
use super::{
    BodyLowerer,
    composition::{Member, Selection},
};
use crate::{
    diagnostic::Diagnostics,
    ir::{ast, hir},
    project::PackageId,
    semantic::{FunctionType, TypeId, TypeKind},
    source::Span,
};

pub(super) struct ResolvedMethodCandidate {
    pub(super) declaration: Span,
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
            for (package_id, _, declaration) in &declarations {
                if let Some(signature) =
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

    pub(super) fn binary_operator_rhs_types(
        &mut self,
        name: ast::OperatorName,
        receiver: &hir::Expr,
        span: Span,
    ) -> Vec<TypeId> {
        let declarations = self.operator_declarations(name, receiver.ty, 2, span);
        let mut types = Vec::new();
        for receiver in self.operator_receivers(receiver) {
            for (package_id, _, declaration) in &declarations {
                if let Some(signature) = self.resolve_operator_candidate(
                    *package_id,
                    declaration,
                    &[Some(receiver.ty), None],
                ) {
                    types.push(signature.parameters[1].ty);
                }
            }
        }
        types
    }

    pub(super) fn contextual_operator_rhs(
        &mut self,
        name: ast::OperatorName,
        receiver: &hir::Expr,
        source: Option<&ast::Expr>,
        span: Span,
    ) -> Option<Option<TypeId>> {
        let types = self.binary_operator_rhs_types(name, receiver, span);
        if let [ty] = types.as_slice() {
            return Some(Some(*ty));
        }
        let mut applicable = types.into_iter().filter(|ty| {
            source.map_or_else(
                || self.types.is_numeric(*ty),
                |expr| self.literal_kind_matches(expr, *ty),
            )
        });
        let first = applicable.next();
        if applicable.next().is_some() {
            return self.fail(span, "ambiguous binary operator for untyped right operand");
        }
        Some(first)
    }

    fn literal_kind_matches(&self, source: &ast::Expr, ty: TypeId) -> bool {
        match source {
            ast::Expr::Literal(ast::Literal::Int(..)) => self.types.is_numeric(ty),
            ast::Expr::Literal(ast::Literal::Float(..)) => {
                self.types.is_float(ty) || self.types.fixed_fraction(ty).is_some()
            }
            ast::Expr::Literal(ast::Literal::Nil(..)) => matches!(
                self.types.underlying_kind(ty),
                Some(
                    TypeKind::Pointer(_)
                        | TypeKind::Function(_)
                        | TypeKind::Interface(_)
                        | TypeKind::Map { .. }
                )
            ),
            ast::Expr::Unary { expr, .. } => self.literal_kind_matches(expr, ty),
            ast::Expr::Binary { op, lhs, rhs, .. } => {
                let rhs_ty = if matches!(op, ast::BinaryOp::ShiftLeft | ast::BinaryOp::ShiftRight) {
                    TypeId::U32
                } else {
                    ty
                };
                self.literal_kind_matches(lhs, ty) && self.literal_kind_matches(rhs, rhs_ty)
            }
            _ => false,
        }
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
            for (package_id, logical_path, declaration) in &declarations {
                let Some(signature) =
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
                let symbol = super::super::canonical_operator_symbol(
                    logical_path,
                    name,
                    &parameters,
                    self.types,
                    self.universe,
                );
                self.record_generation_type(actual_arguments[0].ty);
                self.reference(span, declaration.span);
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
    ) -> Vec<(PackageId, String, ast::OperatorDecl)> {
        let mut base = receiver;
        while self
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
        let Some(declaration) = self.types.get(base).and_then(|ty| ty.name.as_ref()) else {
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
                    .filter(move |operator| {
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
                    .map(move |operator| {
                        (package.id, package.logical_path.clone(), operator.clone())
                    })
            })
            .collect()
    }

    fn resolve_operator_candidate(
        &mut self,
        package_id: PackageId,
        declaration: &ast::OperatorDecl,
        known: &[Option<TypeId>],
    ) -> Option<hir::Signature> {
        if declaration.signature.params.len() != known.len() {
            return None;
        }
        let mut diagnostics = Diagnostics::new();
        let signature = self.types.without_struct_layout_sites(|types| {
            super::super::types::resolve_signature(
                package_id,
                &declaration.signature,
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
        Some(signature)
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
        self.reference(span, source.span);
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
        if self.builtin_name(source) == Some("free") {
            return self.fail(
                source.span(),
                "free returns no value and requires a statement or defer",
            );
        }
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
        match callee.as_ref() {
            ast::Expr::Selector { base, field, .. }
                if !matches!(base.as_ref(), ast::Expr::Name(path)
                    if path.segments.len() == 1 && !self.path_starts_with_value(path)
                        && self.imported_package(&path.segments[0].name, path.span).is_some()) =>
            {
                if let Some(call) = self.lower_method_call(base, &field.name, args, *span, false) {
                    return call;
                }
            }
            ast::Expr::Name(path)
                if path.segments.len() >= 2
                    && (self.path_starts_with_value(path) || self.imported_value_path(path)) =>
            {
                let base = ast::Expr::Name(ast::Path {
                    segments: path.segments[..path.segments.len() - 1].to_vec(),
                    span: path.span,
                });
                let name = &path.segments.last()?.name;
                let imported = !self.path_starts_with_value(path);
                if let Some(call) = self.lower_method_call(&base, name, args, *span, imported) {
                    return call;
                }
            }
            _ => {}
        }
        let callee = self.lower_value(callee, None)?;
        let Some(TypeKind::Function(signature)) = self.types.underlying_kind(callee.ty) else {
            return self.fail(callee.span, "called expression is not a function");
        };
        self.build_call(
            callee,
            signature.clone(),
            Vec::new(),
            args,
            *span,
            "function",
        )
    }

    pub(super) fn path_starts_with_value(&self, path: &ast::Path) -> bool {
        let Some(first) = path.segments.first() else {
            return false;
        };
        self.has_local(&first.name)
            || self.constants.contains_key(&first.name)
            || self
                .universe
                .iter()
                .find(|package| package.id == self.package_id)
                .is_some_and(|package| package.value_visible_from(&first.name, path.span))
    }

    fn imported_value_path(&self, path: &ast::Path) -> bool {
        path.segments.len() >= 3
            && self
                .imported_package(&path.segments[0].name, path.span)
                .is_some_and(|id| {
                    self.universe.iter().any(|package| {
                        package.id == id
                            && package.value_visible_from(&path.segments[1].name, path.span)
                    })
                })
    }

    fn lower_method_call(
        &mut self,
        base: &ast::Expr,
        name: &str,
        args: &[ast::Expr],
        span: Span,
        imported: bool,
    ) -> Option<Option<hir::Call>> {
        let receiver = match self.lower_value(base, None) {
            Some(receiver) => receiver,
            None => return Some(None),
        };
        let key = self.selector_key(name);
        if matches!(
            self.types.underlying_kind(receiver.ty),
            Some(TypeKind::Interface(_))
        ) {
            let Some((callee, signature)) = self.interface_method(receiver, key, span) else {
                return Some(None);
            };
            return Some(self.build_call(callee, signature, Vec::new(), args, span, "method"));
        }

        let pointee = match self.types.underlying_kind(receiver.ty) {
            Some(TypeKind::Pointer(pointee)) => Some(*pointee),
            _ => None,
        };
        let addressable = self.addressable(&receiver) && !self.is_raw_place(&receiver);
        let prefer_pointee_fields = imported
            && !matches!(
                self.types.underlying_kind(pointee.unwrap_or(receiver.ty)),
                Some(TypeKind::Struct(structure)) if structure.fields.iter().any(|field| field.embedded)
            );
        let (selected, dereference) =
            self.select_method_member(receiver.ty, &key, addressable, prefer_pointee_fields, span);
        let (path, candidate) = match selected {
            Selection::Found(path, Member::Method(candidate)) => (path, candidate),
            Selection::Found(_, Member::Field) => return None,
            Selection::Ambiguous => {
                return Some(self.fail(span, format!("ambiguous promoted member `{name}`")));
            }
            Selection::Missing => {
                if self.private_method_exists(receiver.ty, &key, addressable, span) {
                    return Some(self.fail(span, format!("method `{name}` is not exported")));
                }
                return None;
            }
        };
        self.reference(span, candidate.declaration);
        let signature = candidate.signature.function_type();
        let selected_ty = signature.parameters[0];
        let receiver = if receiver.ty == selected_ty && path.is_empty() {
            receiver
        } else {
            let receiver = if dereference {
                hir::Expr {
                    ty: pointee?,
                    span,
                    kind: hir::ExprKind::Dereference(Box::new(receiver)),
                }
            } else {
                receiver
            };
            let receiver = Self::embedded_path(receiver, &path, span);
            if receiver.ty == selected_ty {
                receiver
            } else {
                hir::Expr {
                    ty: selected_ty,
                    span,
                    kind: hir::ExprKind::AddressOf(Box::new(receiver)),
                }
            }
        };
        self.record_generation_type(receiver.ty);
        let mut bound = signature.clone();
        bound.parameters.remove(0);
        let bound_ty = self.types.function(bound.clone(), span);
        self.record_generation_type(bound_ty);
        let callee = hir::Expr {
            kind: hir::ExprKind::Function(candidate.symbol),
            ty: self.types.function(signature.clone(), span),
            span,
        };
        Some(self.build_call(callee, signature, vec![receiver], args, span, "method"))
    }

    pub(super) fn select_method_member(
        &mut self,
        receiver: TypeId,
        key: &crate::semantic::MethodKey,
        addressable: bool,
        prefer_pointee_fields: bool,
        span: Span,
    ) -> (Selection, bool) {
        let rooted_pointer = matches!(self.types.kind(receiver), Some(TypeKind::Pointer(_)));
        let pointee = match self.types.underlying_kind(receiver) {
            Some(TypeKind::Pointer(pointee)) => Some(*pointee),
            _ => None,
        };
        // A defined pointer's field selectors operate on its pointee. Keep
        // those existing selectors when also considering its declared methods.
        if prefer_pointee_fields
            && !rooted_pointer
            && let Some(pointee) = pointee
        {
            let fields = self.select_member(pointee, key, true, span);
            if matches!(
                fields,
                Selection::Found(_, Member::Field) | Selection::Ambiguous
            ) {
                return (fields, true);
            }
        }
        let root = pointee.filter(|_| rooted_pointer).unwrap_or(receiver);
        let mut dereference = rooted_pointer;
        let mut selected = self.select_member(root, key, rooted_pointer || addressable, span);
        if matches!(selected, Selection::Missing)
            && let Some(pointee) = pointee.filter(|_| !rooted_pointer)
        {
            selected = self.select_member(pointee, key, false, span);
            dereference = true;
        }
        (selected, dereference)
    }

    pub(super) fn private_method_exists(
        &mut self,
        receiver: TypeId,
        key: &crate::semantic::MethodKey,
        addressable: bool,
        span: Span,
    ) -> bool {
        if key.private_owner.is_none() {
            return false;
        }
        let (root, pointer) = match self.types.kind(receiver) {
            Some(TypeKind::Pointer(pointee)) => (*pointee, true),
            _ => (receiver, false),
        };
        let owners = self
            .universe
            .iter()
            .filter(|package| package.id != self.package_id)
            .map(|package| package.method_owner.clone())
            .collect::<Vec<_>>();
        owners.iter().any(|owner| {
            let private = crate::semantic::MethodKey::new(&key.name, owner);
            matches!(
                self.select_member(root, &private, pointer || addressable, span),
                Selection::Found(_, Member::Method(_))
            )
        })
    }

    pub(super) fn interface_method(
        &mut self,
        receiver: hir::Expr,
        key: crate::semantic::MethodKey,
        span: Span,
    ) -> Option<(hir::Expr, FunctionType)> {
        let Some(TypeKind::Interface(methods)) = self.types.underlying_kind(receiver.ty) else {
            return None;
        };
        let Some(method) = methods.iter().find(|method| method.key == key).cloned() else {
            return self.fail(
                span,
                format!("interface has no visible method `{}`", key.name),
            );
        };
        let receiver_type = self.types.pointer(TypeId::BOOL, span);
        let mut abi_signature = method.signature.clone();
        abi_signature.parameters.insert(0, receiver_type);
        let callee = hir::Expr {
            kind: hir::ExprKind::InterfaceMethod {
                receiver: Box::new(receiver),
                key,
                receiver_type,
            },
            ty: self.types.function(abi_signature, span),
            span,
        };
        Some((callee, method.signature))
    }

    fn build_call(
        &mut self,
        callee: hir::Expr,
        signature: FunctionType,
        mut arguments: Vec<hir::Expr>,
        args: &[ast::Expr],
        span: Span,
        kind: &str,
    ) -> Option<hir::Call> {
        let expected = &signature.parameters[arguments.len()..];
        let fixed_count = expected.len() - usize::from(signature.variadic);
        if args.len() < fixed_count || (!signature.variadic && args.len() != fixed_count) {
            let at_least = if signature.variadic { "at least " } else { "" };
            return self.fail(
                span,
                format!(
                    "{kind} expects {at_least}{fixed_count} arguments, found {}",
                    args.len()
                ),
            );
        }
        let (fixed, tail) = args.split_at(fixed_count);
        for (index, (argument, parameter)) in fixed.iter().zip(expected).enumerate() {
            let Some(value) = self.lower_value(argument, Some(*parameter)) else {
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
        if signature.variadic {
            let ty = expected[fixed_count];
            let element = self.slice_element(ty, span)?;
            let packed = if let [ast::Expr::Spread(value, _)] = tail {
                let value = self.lower_value(value, None)?;
                if self.slice_element(value.ty, value.span)? != element {
                    return self.fail(
                        value.span,
                        "variadic spread requires identical slice element types",
                    );
                }
                if value.ty == ty {
                    value
                } else {
                    let span = value.span;
                    hir::Expr {
                        kind: hir::ExprKind::Cast {
                            value: Box::new(value),
                        },
                        ty,
                        span,
                    }
                }
            } else {
                if let Some(spread) = tail.iter().find(|arg| matches!(arg, ast::Expr::Spread(..))) {
                    return self.fail(
                        spread.span(),
                        "variadic arguments require elements or one final spread",
                    );
                }
                let values = tail
                    .iter()
                    .map(|value| self.lower_value(value, Some(element)))
                    .collect::<Option<_>>()?;
                self.pack_slice(ty, element, values, span)?
            };
            arguments.push(packed);
        }
        Some(hir::Call {
            callee: Box::new(callee),
            signature,
            arguments,
            span,
        })
    }

    pub(super) fn resolve_method_candidate(
        &mut self,
        package_id: PackageId,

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
        if !package.visible_from(method.span, caller)
            && package.visible_from(declaration.span, caller)
        {
            return None;
        }
        let symbol =
            super::super::canonical_method_symbol(&logical_path, &receiver_name, &method.name.name);
        let mut diagnostics = Diagnostics::new();
        let signature = super::super::types::resolve_method_signature(
            package_id,
            receiver,
            &method.signature,
            self.universe,
            self.types,
            &mut diagnostics,
        )?;
        if signature.parameters.first().map(|parameter| parameter.ty) != Some(actual_receiver) {
            return None;
        }
        Some(ResolvedMethodCandidate {
            signature,
            symbol,
            declaration: method.span,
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
        if let [index @ ast::Expr::Index { .. }] = source
            && matches!(expected, [_, _])
            && matches!(context, "declaration" | "assignment")
        {
            let lookup = self.lower_value(index, None)?;
            if !matches!(lookup.kind, hir::ExprKind::MapLookup { .. }) {
                return self.fail(
                    span,
                    format!("{context} value count mismatch: expected 2, found 1"),
                );
            }
            for (expected, actual) in expected.iter().zip([lookup.ty, TypeId::BOOL]) {
                if let Some(expected) = expected
                    && *expected != actual
                {
                    return self.type_mismatch(span, *expected, actual);
                }
            }
            return Some(hir::ValueList::MapLookup(lookup));
        }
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
