//! Expression typing and name resolution.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeTable},
};

impl BodyLowerer<'_> {
    pub(super) fn lower_expr(
        &mut self,
        expr: &ast::Expr,
        expected: Option<crate::semantic::TypeId>,
    ) -> Option<hir::Expr> {
        let value = self.lower_expr_inner(expr, expected)?;
        self.record_source_expression(expr, &value);
        Some(value)
    }

    fn has_custom_fixed_sign(&mut self, expr: &ast::Expr, ty: crate::semantic::TypeId) -> bool {
        if self.types.underlying_id(ty) == Some(ty) {
            return false;
        }
        let ast::Expr::Unary {
            op, expr: operand, ..
        } = expr
        else {
            return false;
        };
        let name = if *op == ast::UnaryOp::Plus {
            ast::OperatorName::Add
        } else {
            ast::OperatorName::Sub
        };
        let receiver = hir::Expr {
            ty,
            span: operand.span(),
            kind: hir::ExprKind::Fixed(0),
        };
        self.unique_operator_parameter_types(name, &receiver, &[Some(ty)], expr.span())
            .is_some()
            || self.has_custom_fixed_sign(operand, ty)
    }

    fn lower_expr_inner(
        &mut self,
        expr: &ast::Expr,
        expected: Option<crate::semantic::TypeId>,
    ) -> Option<hir::Expr> {
        use crate::semantic::{TypeId, TypeKind};

        if self.builtin_name(expr) == Some("alloc") {
            let value = self.lower_buffer_alloc(expr, false)?;
            return self.constant_use(value, expected, expr.span());
        }
        if matches!(self.builtin_name(expr), Some("len")) {
            let value = self.lower_len_builtin(expr)?;
            return self.constant_use(value, expected, expr.span());
        }
        if matches!(self.builtin_name(expr), Some("cap" | "append")) {
            let value = self.lower_slice_builtin(expr)?;
            return self.constant_use(value, expected, expr.span());
        }
        if matches!(self.builtin_name(expr), Some("here")) {
            let value = self.lower_here_builtin(expr)?;
            return self.constant_use(value, expected, expr.span());
        }

        if let Some(ty) = expected
            && let Some(fraction) = self.types.fixed_fraction(ty)
            && let Some((text, negative)) = signed_literal(expr)
            && !self.has_custom_fixed_sign(expr, ty)
        {
            let kind = match crate::numeric_literal::fixed(text, fraction, negative) {
                Ok(bits) => hir::ExprKind::Fixed(bits),
                Err(_) if self.defer_value_evaluation => {
                    self.discarded_constant_input = true;
                    hir::ExprKind::Zero
                }
                Err(message) => return self.fail(expr.span(), message),
            };
            return Some(hir::Expr {
                kind,
                ty,
                span: expr.span(),
            });
        }
        let (kind, ty) = match expr {
            ast::Expr::Literal(ast::Literal::Int(value, _)) => {
                let ty = expected.unwrap_or(TypeId::I32);
                if !self.types.is_numeric(ty) {
                    return self.fail(expr.span(), "integer literal requires a numeric type");
                }
                let Some(value) = crate::numeric_literal::integer_exact(value) else {
                    return self.fail(expr.span(), "invalid or out-of-range integer literal");
                };
                use num_traits::ToPrimitive;
                if self.types.is_float(ty) {
                    let result = match self.types.underlying_kind(ty) {
                        Some(TypeKind::F32) => value
                            .to_f32()
                            .filter(|v| v.is_finite())
                            .map(|v| hir::ExprKind::Float32(v.to_bits())),
                        _ => value
                            .to_f64()
                            .filter(|v| v.is_finite())
                            .map(|v| hir::ExprKind::Float64(v.to_bits())),
                    };
                    return match result {
                        Some(kind) => Some(hir::Expr {
                            kind,
                            ty,
                            span: expr.span(),
                        }),
                        None => self.fail(expr.span(), "floating-point literal out of range"),
                    };
                }
                if !self.types.is_signed_integer(ty)
                    && let Some(bits) = value.to_u64()
                {
                    (hir::ExprKind::Integer(bits), ty)
                } else if let Some(bits) = value.to_i64() {
                    (hir::ExprKind::Integer(bits as u64), ty)
                } else {
                    let (_, digits) = value.to_radix_be(128);
                    return Some(super::integer_literal::balanced(&digits, ty, expr.span()));
                }
            }
            ast::Expr::Literal(ast::Literal::Float(value, _)) => {
                let ty = expected.unwrap_or(TypeId::F32);
                let result = match self.types.underlying_kind(ty) {
                    Some(TypeKind::F32) => crate::numeric_literal::float(value)
                        .map(|v| hir::ExprKind::Float32(v.to_bits())),
                    Some(TypeKind::F64) => crate::numeric_literal::double(value)
                        .map(|v| hir::ExprKind::Float64(v.to_bits())),
                    _ => {
                        Err("floating-point literal requires a floating-point or fixed-point type")
                    }
                };
                match result {
                    Ok(kind) => (kind, ty),
                    Err(message) => return self.fail(expr.span(), message),
                }
            }
            ast::Expr::Literal(ast::Literal::Bool(value, _)) => {
                let ty = expected.unwrap_or(TypeId::BOOL);
                if !matches!(self.types.underlying_kind(ty), Some(TypeKind::Bool)) {
                    return self.fail(expr.span(), "boolean literal requires bool type");
                }
                (hir::ExprKind::Bool(*value), ty)
            }
            ast::Expr::Literal(ast::Literal::Nil(_)) => {
                let Some(ty) = expected else {
                    return self.fail(
                        expr.span(),
                        "`nil` requires a managed reference, function, interface, or map type context",
                    );
                };
                if !matches!(
                    self.types.underlying_kind(ty),
                    Some(
                        TypeKind::Pointer(_)
                            | TypeKind::Function(_)
                            | TypeKind::Interface(_)
                            | TypeKind::Map { .. }
                    )
                ) {
                    return self.fail(
                        expr.span(),
                        "nil requires a pointer or function type, an interface type, or a map type",
                    );
                }
                (hir::ExprKind::Nil, ty)
            }
            ast::Expr::Literal(ast::Literal::String(source, span)) => {
                let bytes = match crate::string_literal::decode(source) {
                    Ok(bytes) => bytes,
                    Err(message) => return self.fail(*span, message),
                };
                return self.lower_string_bytes(bytes, *span, expected);
            }
            ast::Expr::Name(path) if path.segments.len() == 1 => {
                let name = &path.segments[0].name;
                if name == "_" {
                    return self.fail(path.span, "blank identifier `_` cannot be used as a value");
                }
                if let Some((value, declaration)) = self.constants.get(name).cloned() {
                    self.read_local(declaration);
                    return self.local_constant_use(value, expected, declaration, path.span);
                }
                let Some(local) = self.local_binding(name, path.span) else {
                    if self.poisoned_names.contains(name) {
                        return self.suppress_poisoned_failure();
                    }
                    return self.package_value(self.package_id, name, expected, path.span);
                };
                let ty = self.locals.get(local.0 as usize)?.ty;
                if self.write_target != Some(path.span) {
                    let declaration = if self.names.contains_key(name) {
                        self.locals[local.0 as usize].span
                    } else {
                        self.outer_names.get(name)?.1
                    };
                    self.read_local(declaration);
                }
                if let Some(expected) = expected
                    && expected != ty
                {
                    return self.type_mismatch(path.span, expected, ty);
                }
                (hir::ExprKind::Local(local), ty)
            }
            ast::Expr::Lambda {
                signature,
                body,
                span,
            } => {
                let value = self.lower_lambda(signature, body, *span)?;
                if let Some(expected) = expected
                    && expected != value.ty
                {
                    return self.type_mismatch(*span, expected, value.ty);
                }
                return Some(value);
            }
            ast::Expr::Unary { op, expr, .. } => {
                if matches!(op, ast::UnaryOp::AddrOf | ast::UnaryOp::Deref) {
                    let value = self.lower_expr(expr, None)?;
                    let result = if *op == ast::UnaryOp::AddrOf {
                        if self.is_buffer_element(&value) {
                            return self
                                .fail(expr.span(), "cannot take the address of a buffer element");
                        }
                        if self.is_raw_place(&value) {
                            return self.fail(
                                expr.span(),
                                "cannot take the address of a raw pointer place",
                            );
                        }
                        if !self.addressable(&value)
                            && !matches!(expr.as_ref(), ast::Expr::Composite { .. })
                        {
                            return self.fail(
                                expr.span(),
                                "address-of requires an addressable expression",
                            );
                        }
                        let ty = self.types.pointer(value.ty, expr.span());
                        hir::Expr {
                            kind: hir::ExprKind::AddressOf(Box::new(value)),
                            ty,
                            span: expr.span(),
                        }
                    } else {
                        let ty = match self.types.underlying_kind(value.ty) {
                            Some(TypeKind::Pointer(ty)) => *ty,
                            Some(TypeKind::RawPointer(ty)) => {
                                let ty = *ty;
                                self.require_raw_access(ty, expr.span())?;
                                ty
                            }
                            _ => return self.fail(expr.span(), "dereference requires a pointer"),
                        };
                        hir::Expr {
                            ty,
                            span: expr.span(),
                            kind: hir::ExprKind::Dereference(Box::new(value)),
                        }
                    };
                    return self.constant_use(result, expected, expr.span());
                }
                let operand =
                    self.lower_expr(expr, contextual_literal(expr).then_some(expected).flatten())?;
                if matches!(op, ast::UnaryOp::Plus | ast::UnaryOp::Minus) {
                    let name = if *op == ast::UnaryOp::Plus {
                        ast::OperatorName::Add
                    } else {
                        ast::OperatorName::Sub
                    };
                    if let Some(call) =
                        self.matching_operator_call(name, vec![operand.clone()], expr.span())?
                    {
                        let [ty] = call.signature.returns.as_slice() else {
                            return self.fail(expr.span(), "unary operator must return one value");
                        };
                        let value = hir::Expr {
                            ty: *ty,
                            kind: hir::ExprKind::Call(Box::new(call)),
                            span: expr.span(),
                        };
                        return self.constant_use(value, expected, expr.span());
                    }
                }
                let builtin = match op {
                    ast::UnaryOp::Plus | ast::UnaryOp::Minus | ast::UnaryOp::BitNot
                        if self.types.is_integer(operand.ty) =>
                    {
                        true
                    }
                    ast::UnaryOp::BitNot if self.types.fixed_fraction(operand.ty).is_some() => true,
                    ast::UnaryOp::Plus | ast::UnaryOp::Minus
                        if self.types.is_float(operand.ty)
                            || self.types.fixed_fraction(operand.ty).is_some() =>
                    {
                        true
                    }
                    ast::UnaryOp::Not
                        if matches!(
                            self.types.underlying_kind(operand.ty),
                            Some(TypeKind::Bool)
                        ) =>
                    {
                        true
                    }
                    _ => false,
                };
                if !builtin {
                    return self.fail(expr.span(), "invalid unary operand type");
                }
                let ty = operand.ty;
                if expected.is_some_and(|expected| expected != ty) {
                    return self.type_mismatch(expr.span(), expected.unwrap(), ty);
                }
                (
                    hir::ExprKind::Unary {
                        op: *op,
                        operand: Box::new(operand),
                    },
                    ty,
                )
            }
            ast::Expr::Binary { op, lhs, rhs, .. } => {
                if matches!(op, ast::BinaryOp::AndAnd | ast::BinaryOp::OrOr) {
                    let lhs = self.lower_expr(lhs, expected)?;
                    if !matches!(self.types.underlying_kind(lhs.ty), Some(TypeKind::Bool)) {
                        return self.fail(expr.span(), "logical operands must have type bool");
                    }
                    // Keep the RHS for constant eligibility and static checks,
                    // but do not evaluate values on a provably skipped branch.
                    let saved = self.defer_value_evaluation;
                    let skipped = self.short_circuit_result(*op, &lhs).is_some();
                    let discarded_before_rhs = self.discarded_constant_input;
                    self.defer_value_evaluation = saved || skipped;
                    let rhs = self.lower_expr(rhs, Some(lhs.ty));
                    self.defer_value_evaluation = saved;
                    if skipped {
                        // Placeholders used for skipped values cannot affect this result.
                        self.discarded_constant_input = discarded_before_rhs;
                    }
                    let rhs = rhs?;
                    return Some(hir::Expr {
                        ty: lhs.ty,
                        span: expr.span(),
                        kind: hir::ExprKind::Binary {
                            op: *op,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                    });
                }
                let comparison = matches!(
                    op,
                    ast::BinaryOp::Eq
                        | ast::BinaryOp::Ne
                        | ast::BinaryOp::Lt
                        | ast::BinaryOp::Le
                        | ast::BinaryOp::Gt
                        | ast::BinaryOp::Ge
                );
                let nil_comparison =
                    matches!(lhs.as_ref(), ast::Expr::Literal(ast::Literal::Nil(_)))
                        ^ matches!(rhs.as_ref(), ast::Expr::Literal(ast::Literal::Nil(_)));
                let (lhs, rhs, custom_receiver) =
                    if matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne)
                        && matches!(lhs.as_ref(), ast::Expr::Literal(ast::Literal::Nil(_)))
                        && !matches!(rhs.as_ref(), ast::Expr::Literal(ast::Literal::Nil(_)))
                    {
                        // A nil literal has no default type. Borrow the typed operand's
                        // context in either order; keep HIR operands in source order.
                        let rhs = self.lower_expr(rhs, None)?;
                        (self.lower_expr(lhs, Some(rhs.ty))?, rhs, false)
                    } else {
                        let operator = binary_operator_name(*op);
                        let shift =
                            matches!(op, ast::BinaryOp::ShiftLeft | ast::BinaryOp::ShiftRight);
                        let contextual_left = contextual_literal(lhs);
                        let typed_right = !contextual_literal(rhs);
                        let lhs_expected = (!comparison && contextual_left)
                            .then_some(expected)
                            .flatten();
                        let mut known_rhs = None;
                        let operand_context = if contextual_left
                            && typed_right
                            && !shift
                            && (operator.is_some() || lhs_expected.is_none())
                        {
                            let right = self.lower_expr(rhs, None)?;
                            let ty = (self.types.is_numeric(right.ty)
                                || matches!(
                                    self.types.underlying_kind(right.ty),
                                    Some(TypeKind::String)
                                ))
                            .then_some(right.ty);
                            known_rhs = Some(right);
                            ty
                        } else {
                            None
                        };
                        // Context from a required result can type a literal for builtin
                        // arithmetic, but cannot introduce an operator receiver.
                        let custom_receiver = !contextual_left || operand_context.is_some();
                        let lhs_expected = operand_context.or(lhs_expected);
                        let lhs = self.lower_expr(lhs, lhs_expected)?;
                        if known_rhs.is_none() && operator.is_some() && typed_right {
                            known_rhs = Some(self.lower_expr(rhs, None)?);
                        }
                        let inferred = if let Some(operator) = operator
                            && custom_receiver
                            && known_rhs.is_none()
                        {
                            self.contextual_operator_rhs(operator, &lhs, Some(rhs), rhs.span())?
                        } else {
                            None
                        };
                        if operator.is_some()
                            && known_rhs.is_none()
                            && inferred.is_none()
                            && !self.types.is_numeric(lhs.ty)
                            && !matches!(self.types.underlying_kind(lhs.ty), Some(TypeKind::String))
                        {
                            return self.fail(expr.span(), "invalid binary operand type");
                        }
                        let rhs = if let Some(rhs) = known_rhs {
                            rhs
                        } else if let Some(rhs_ty) = bitwise_rhs_boundary(self.types, *op, lhs.ty) {
                            self.lower_value(rhs, Some(rhs_ty))?
                        } else {
                            self.lower_expr(rhs, Some(inferred.unwrap_or(lhs.ty)))?
                        };
                        (lhs, rhs, custom_receiver)
                    };
                if custom_receiver
                    && let Some(name) = binary_operator_name(*op)
                    && let Some(call) = self.matching_operator_call(
                        name,
                        vec![lhs.clone(), rhs.clone()],
                        expr.span(),
                    )?
                {
                    let [ty] = call.signature.returns.as_slice() else {
                        return self.fail(expr.span(), "binary operator must return one value");
                    };
                    let value = hir::Expr {
                        ty: *ty,
                        kind: hir::ExprKind::Call(Box::new(call)),
                        span: expr.span(),
                    };
                    return self.constant_use(value, expected, expr.span());
                }
                let operand_kind = self.types.underlying_kind(lhs.ty);
                let valid = if self.types.is_integer(lhs.ty) {
                    true
                } else {
                    match operand_kind {
                        Some(TypeKind::Q16 | TypeKind::Q32)
                            if *op == ast::BinaryOp::Rem
                                || bitwise_rhs_boundary(self.types, *op, lhs.ty).is_some() =>
                        {
                            true
                        }
                        Some(TypeKind::F32 | TypeKind::F64 | TypeKind::Q16 | TypeKind::Q32) => {
                            matches!(
                                op,
                                ast::BinaryOp::Add
                                    | ast::BinaryOp::Sub
                                    | ast::BinaryOp::Mul
                                    | ast::BinaryOp::Div
                                    | ast::BinaryOp::Eq
                                    | ast::BinaryOp::Ne
                                    | ast::BinaryOp::Lt
                                    | ast::BinaryOp::Le
                                    | ast::BinaryOp::Gt
                                    | ast::BinaryOp::Ge
                            )
                        }
                        Some(TypeKind::Bool | TypeKind::Pointer(_)) => {
                            matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne)
                        }
                        Some(TypeKind::Array { .. } | TypeKind::Struct(_)) => {
                            matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne)
                                && self.types.supports_value_equality(lhs.ty)
                        }
                        Some(TypeKind::String) => matches!(
                            op,
                            ast::BinaryOp::Add | ast::BinaryOp::Eq | ast::BinaryOp::Ne
                        ),
                        Some(TypeKind::Function(_))
                            if !matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne) =>
                        {
                            false
                        }
                        Some(TypeKind::Map { .. }) => {
                            if !nil_comparison
                                || !matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne)
                            {
                                return self
                                    .fail(expr.span(), "map values can only be compared to nil");
                            }
                            true
                        }
                        Some(TypeKind::Interface(_) | TypeKind::Function(_)) => {
                            if nil_comparison && matches!(op, ast::BinaryOp::Eq | ast::BinaryOp::Ne)
                            {
                                true
                            } else {
                                return self.fail(
                                    expr.span(),
                                    if matches!(operand_kind, Some(TypeKind::Function(_))) {
                                        "function values can only be compared to nil"
                                    } else {
                                        "interface values can only be compared to nil"
                                    },
                                );
                            }
                        }
                        _ => false,
                    }
                };
                let builtin_rhs = bitwise_rhs_boundary(self.types, *op, lhs.ty).unwrap_or(lhs.ty);
                if !valid || builtin_rhs != rhs.ty {
                    if lhs.ty != rhs.ty {
                        let parameter = binary_operator_name(*op)
                            .filter(|_| custom_receiver)
                            .and_then(|name| {
                                match self
                                    .binary_operator_rhs_types(name, &lhs, expr.span())
                                    .as_slice()
                                {
                                    [ty] => Some(*ty),
                                    _ => None,
                                }
                            });
                        if valid || parameter.is_some_and(|parameter| parameter != rhs.ty) {
                            return self.type_mismatch(
                                rhs.span,
                                parameter.unwrap_or(builtin_rhs),
                                rhs.ty,
                            );
                        }
                    }
                    return self.fail(expr.span(), "invalid binary operand type");
                }
                let ty = if comparison { TypeId::BOOL } else { lhs.ty };
                if expected.is_some_and(|expected| expected != ty) {
                    return self.fail(expr.span(), "expression type mismatch");
                }
                (
                    hir::ExprKind::Binary {
                        op: *op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    ty,
                )
            }
            ast::Expr::Cast { expr, ty, span } => {
                let ty = self.resolve_type(ty)?;
                if matches!(self.types.underlying_kind(ty), Some(TypeKind::Interface(_))) {
                    if let Some(expected) = expected
                        && expected != ty
                    {
                        return self.type_mismatch(expr.span(), expected, ty);
                    }
                    let value = self.lower_expr(expr, None)?;
                    let kind = self.lower_interface_conversion(value, ty, expr.span())?;
                    return Some(hir::Expr {
                        kind,
                        ty,
                        span: expr.span(),
                    });
                }
                let literal_context = ((self.types.is_integer(ty)
                    && matches!(expr.as_ref(), ast::Expr::Literal(ast::Literal::Int(_, _))))
                    || (self.types.is_float(ty)
                        && matches!(
                            expr.as_ref(),
                            ast::Expr::Literal(ast::Literal::Int(_, _) | ast::Literal::Float(_, _))
                        ))
                    || (self.types.fixed_fraction(ty).is_some() && signed_literal(expr).is_some()))
                .then_some(ty);
                let raw_destination = self.types.is_raw_pointer(ty);
                let literal_context = if raw_destination
                    && matches!(expr.as_ref(), ast::Expr::Literal(ast::Literal::Int(_, _)))
                {
                    Some(TypeId::U32)
                } else {
                    literal_context
                };
                let value = self.lower_expr(expr, literal_context)?;
                let byte_string_conversion = match (
                    self.types.underlying_kind(value.ty),
                    self.types.underlying_kind(ty),
                ) {
                    (Some(TypeKind::String), Some(TypeKind::Slice(element)))
                    | (Some(TypeKind::Slice(element)), Some(TypeKind::String)) => {
                        *element == TypeId::U8
                    }
                    _ => false,
                };
                if byte_string_conversion {
                    return self.constant_use(
                        hir::Expr {
                            kind: hir::ExprKind::StringConvert(Box::new(value)),
                            ty,
                            span: expr.span(),
                        },
                        expected,
                        expr.span(),
                    );
                }
                let raw_conversion = raw_destination || self.types.is_raw_pointer(value.ty);
                if raw_conversion {
                    self.require_unsafe(expr.span())?;
                }
                if self.types.underlying_id(value.ty) == Some(TypeId::BUFFER)
                    && matches!(self.types.kind(ty), Some(TypeKind::RawPointer(TypeId::U8)))
                {
                    return self.constant_use(
                        hir::Expr {
                            kind: hir::ExprKind::BufferRaw(Box::new(value)),
                            ty,
                            span: *span,
                        },
                        expected,
                        *span,
                    );
                }
                let numeric_source = self.types.is_numeric(value.ty);
                let numeric_destination = self.types.is_numeric(ty);
                let valid = if raw_conversion {
                    self.types.allows_raw_pointer_cast(value.ty, ty)
                } else {
                    self.types.underlying_id(value.ty) == self.types.underlying_id(ty)
                        || (numeric_source && numeric_destination)
                };
                if !valid {
                    return self.fail(expr.span(), "invalid explicit type conversion");
                }
                if let Some(expected) = expected
                    && expected != ty
                {
                    return self.type_mismatch(expr.span(), expected, ty);
                }
                (
                    hir::ExprKind::Cast {
                        value: Box::new(value),
                    },
                    ty,
                )
            }
            ast::Expr::BitCast { expr, ty, span } => {
                let ty = self.resolve_type(ty)?;
                let value = self.lower_expr(expr, None)?;
                if !self.types.allows_fixed_bit_cast(value.ty, ty) {
                    return self.fail(*span, "invalid types for bit reinterpretation");
                }
                if let Some(expected) = expected
                    && expected != ty
                {
                    return self.type_mismatch(*span, expected, ty);
                }
                (
                    hir::ExprKind::BitCast {
                        value: Box::new(value),
                    },
                    ty,
                )
            }
            ast::Expr::Selector { base, field, span } => {
                if let ast::Expr::Name(path) = base.as_ref() {
                    if path.segments.len() == 1
                        && !self.has_local(&path.segments[0].name)
                        && !self.constants.contains_key(&path.segments[0].name)
                        && !self
                            .universe
                            .iter()
                            .find(|package| package.id == self.package_id)
                            .is_some_and(|package| {
                                package.value_visible_from(&path.segments[0].name, path.span)
                            })
                    {
                        let qualifier = &path.segments[0].name;
                        let imported = self.imported_package(qualifier, path.span);
                        if let Some(package) = imported {
                            if !field
                                .name
                                .as_bytes()
                                .first()
                                .is_some_and(u8::is_ascii_uppercase)
                            {
                                let kind = if self
                                    .universe
                                    .iter()
                                    .find(|candidate| candidate.id == package)
                                    .is_some_and(|package| {
                                        package.functions.contains_key(&field.name)
                                    }) {
                                    "function"
                                } else {
                                    "symbol"
                                };
                                return self.fail(
                                    *span,
                                    format!(
                                        "{kind} `{}.{}` is not exported",
                                        qualifier, field.name
                                    ),
                                );
                            }
                            self.package().record_import(qualifier, path.span);
                            return self.package_value(package, &field.name, expected, *span);
                        }
                    }
                }
                let base = self.lower_expr(base, None)?;
                let value = self.lower_member_value(base, field, *span)?;
                return self.constant_use(value, expected, *span);
            }
            ast::Expr::Name(path) => {
                if path.segments.len() >= 2 {
                    return self.lower_expr(
                        &ast::Expr::Selector {
                            base: Box::new(ast::Expr::Name(ast::Path {
                                segments: path.segments[..path.segments.len() - 1].to_vec(),
                                span: path.span,
                            })),
                            field: path.segments.last()?.clone(),
                            span: path.span,
                        },
                        expected,
                    );
                }
                return self.fail(path.span, "empty name path");
            }
            ast::Expr::Call { .. } => {
                let call = self.lower_call(expr)?;
                if call.signature.returns.len() != 1 {
                    return self.fail(
                        expr.span(),
                        format!(
                            "single-value expression requires 1 return value, found {}",
                            call.signature.returns.len()
                        ),
                    );
                }
                let ty = call.signature.returns[0];
                if expected.is_some_and(|expected| expected != ty) {
                    return self.fail(expr.span(), "call result type mismatch");
                }
                (hir::ExprKind::Call(Box::new(call)), ty)
            }
            ast::Expr::Index { base, index, span } => {
                let value = self.lower_index(base, index, *span)?;
                return self.constant_use(value, expected, *span);
            }
            ast::Expr::MakeSlice { ty, args, span } => {
                let value = self.lower_slice_make(ty, args, *span, Self::lower_value)?;
                return self.constant_use(value, expected, *span);
            }
            ast::Expr::SliceRange { base, lo, hi, span } => {
                let value = self.lower_slice_range(base, lo, hi, *span)?;
                return self.constant_use(value, expected, *span);
            }
            ast::Expr::Spread(_, span) => {
                return self.fail(
                    *span,
                    "spread requires a variadic argument or append(slice, other...)",
                );
            }
            ast::Expr::Composite { ty, elements, span } => {
                let value = self.lower_composite(ty, elements, *span, Self::lower_value)?;
                return self.constant_use(value, expected, *span);
            }
        };
        let result = hir::Expr {
            kind,
            ty,
            span: expr.span(),
        };
        if matches!(
            result.kind,
            hir::ExprKind::Cast { .. } | hir::ExprKind::BitCast { .. }
        ) && !self.defer_value_evaluation
            && crate::constant::is_constant(&result, self.types)
        {
            return match crate::constant::evaluate(&result, self.types) {
                Ok(value) => {
                    self.record_evaluated(&value);
                    Some(value)
                }
                Err(message) => self.fail(result.span, message),
            };
        }
        Some(result)
    }
}

pub(super) fn binary_operator_name(op: ast::BinaryOp) -> Option<ast::OperatorName> {
    Some(match op {
        ast::BinaryOp::Add => ast::OperatorName::Add,
        ast::BinaryOp::Sub => ast::OperatorName::Sub,
        ast::BinaryOp::Mul => ast::OperatorName::Mul,
        ast::BinaryOp::Div => ast::OperatorName::Div,
        ast::BinaryOp::Rem => ast::OperatorName::Rem,
        _ => return None,
    })
}

pub(super) fn bitwise_rhs_boundary(
    types: &TypeTable,
    op: ast::BinaryOp,
    lhs: TypeId,
) -> Option<TypeId> {
    use ast::BinaryOp::*;
    match op {
        ShiftLeft | ShiftRight => Some(TypeId::U32),
        BitAnd | BitOr | BitXor | BitAndNot => types.fixed_bitwise_mask(lhs),
        _ => None,
    }
}

fn signed_literal(source: &ast::Expr) -> Option<(&str, bool)> {
    match source {
        ast::Expr::Literal(ast::Literal::Int(text, _) | ast::Literal::Float(text, _)) => {
            Some((text, false))
        }
        ast::Expr::Unary {
            op: op @ (ast::UnaryOp::Plus | ast::UnaryOp::Minus),
            expr,
            ..
        } => {
            let (text, negative) = signed_literal(expr)?;
            Some((text, negative ^ (*op == ast::UnaryOp::Minus)))
        }
        _ => None,
    }
}

pub(super) fn contextual_literal(source: &ast::Expr) -> bool {
    match source {
        ast::Expr::Literal(ast::Literal::Bool(_, _) | ast::Literal::String(_, _)) => false,
        ast::Expr::Literal(_) => true,
        ast::Expr::Unary {
            op: ast::UnaryOp::Plus | ast::UnaryOp::Minus | ast::UnaryOp::BitNot,
            expr,
            ..
        } => contextual_literal(expr),
        ast::Expr::Binary {
            op:
                ast::BinaryOp::Add
                | ast::BinaryOp::Sub
                | ast::BinaryOp::Mul
                | ast::BinaryOp::Div
                | ast::BinaryOp::Rem
                | ast::BinaryOp::BitAnd
                | ast::BinaryOp::BitOr
                | ast::BinaryOp::BitXor
                | ast::BinaryOp::BitAndNot
                | ast::BinaryOp::ShiftLeft
                | ast::BinaryOp::ShiftRight,
            lhs,
            rhs,
            ..
        } => contextual_literal(lhs) && contextual_literal(rhs),
        _ => false,
    }
}
