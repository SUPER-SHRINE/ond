//! Constant lookup and evaluation in package/local scope.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    project::PackageId,
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn aggregate_constant(&self, value: &hir::Expr) -> bool {
        matches!(
            self.types.underlying_kind(value.ty),
            Some(crate::semantic::TypeKind::Array { .. } | crate::semantic::TypeKind::Struct(_))
        )
    }

    fn anonymous_static(&mut self, value: hir::Expr, declaration: Span) -> hir::Expr {
        let ty = value.ty;
        let use_span = value.span;
        let package = self
            .universe
            .iter()
            .find(|package| package.id == self.package_id)
            .expect("body package must exist in the type universe");
        let symbol = super::super::canonical_symbol_name(
            &package.logical_path,
            &format!(
                "\u{1f}const.{}.{}.{}",
                declaration.file.0, declaration.start, declaration.end
            ),
        );
        self.add_static(hir::Static {
            symbol: symbol.clone(),
            value: value.clone(),
            exported: false,
            span: declaration,
        });
        self.static_values.insert(symbol.clone(), value);
        hir::Expr {
            kind: hir::ExprKind::Global(symbol),
            ty,
            span: use_span,
        }
    }

    fn named_static(
        &mut self,
        package_id: PackageId,
        name: &str,
        value: &hir::Expr,
        span: Span,
    ) -> hir::Expr {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == package_id)
            .expect("constant package must exist in the type universe");
        let symbol = super::super::canonical_symbol_name(&package.logical_path, name);
        self.static_values.insert(symbol.clone(), value.clone());
        hir::Expr {
            kind: hir::ExprKind::Global(symbol),
            ty: value.ty,
            span,
        }
    }

    pub(in super::super) fn lower_constant_spec(
        &mut self,
        spec: &ast::ConstSpec,
    ) -> Option<Vec<hir::Expr>> {
        if spec.names.len() != spec.values.len() {
            return self.fail(spec.span, "constant declaration value count mismatch");
        }
        let expected = match &spec.ty {
            Some(ty) => Some(self.resolve_type(ty)?),
            None => None,
        };
        let mut values = Vec::new();
        for (name, source) in spec.names.iter().zip(&spec.values) {
            let value = self.constant_expr(source, expected)?;
            if name.name != "_" {
                values.push(value);
            }
        }
        Some(values)
    }
    pub(in super::super) fn constant_use(
        &mut self,
        mut value: hir::Expr,
        expected: Option<crate::semantic::TypeId>,
        span: Span,
    ) -> Option<hir::Expr> {
        if let Some(expected) = expected
            && expected != value.ty
        {
            return self.type_mismatch(span, expected, value.ty);
        }
        value.span = span;
        Some(value)
    }

    pub(super) fn local_constant_use(
        &mut self,
        value: hir::Expr,
        expected: Option<crate::semantic::TypeId>,
        declaration: Span,
        use_span: Span,
    ) -> Option<hir::Expr> {
        let value = self.constant_use(value, expected, use_span)?;
        self.record_evaluated(&value);
        if self.constant_depth == 0 && self.aggregate_constant(&value) {
            return Some(self.anonymous_static(value, declaration));
        }
        Some(value)
    }

    pub(super) fn add_static(&mut self, item: hir::Static) {
        if !self
            .statics
            .iter()
            .any(|existing| existing.symbol == item.symbol)
        {
            self.statics.push(item);
        }
    }

    pub(in super::super) fn package_value(
        &mut self,
        package_id: PackageId,
        name: &str,
        expected: Option<crate::semantic::TypeId>,
        span: Span,
    ) -> Option<hir::Expr> {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == package_id)?;
        let Some((annotation, source)) = package.constants.get(name).cloned() else {
            if package.globals.contains_key(name) {
                let value = self.global_value(package_id, name, span)?;
                return self.constant_use(value, expected, span);
            }
            if package.functions.contains_key(name) {
                let value = self.function_value(package_id, name, span)?;
                return self.constant_use(value, expected, span);
            }
            return if package.values.contains(name) {
                self.fail(
                    span,
                    format!("package symbol `{name}` cannot be used as a value"),
                )
            } else {
                self.fail(span, format!("unknown identifier `{name}`"))
            };
        };
        if !package.visible_from(source.span(), span) {
            return self.fail(span, package.visibility_error("constant", name));
        }
        self.reference(span, source.span());
        let key = (package_id, name.to_string());
        if !self.const_stack.insert(key.clone()) {
            return self.fail(span, format!("constant dependency cycle at `{name}`"));
        }
        let saved_package = self.package_id;
        let saved_names = std::mem::take(&mut self.names);
        let outer_names = std::mem::take(&mut self.outer_names);
        let captures = std::mem::take(&mut self.captures);
        let saved_constants = std::mem::take(&mut self.constants);
        let in_unsafe = std::mem::take(&mut self.in_unsafe);
        self.package_id = package_id;
        // Validate struct layout at the declaration, before caller substitutions.
        let layout_recording = self.types.set_struct_layout_site_recording(false);
        let value = (|| {
            let ty = match annotation {
                Some(ref ty) => Some(self.resolve_type(ty)?),
                None => None,
            };
            self.constant_expr(&source, ty)
        })();
        self.types
            .set_struct_layout_site_recording(layout_recording);
        self.in_unsafe = in_unsafe;
        self.package_id = saved_package;
        self.names = saved_names;
        self.outer_names = outer_names;
        self.captures = captures;
        self.constants = saved_constants;
        self.const_stack.remove(&key);
        let value = value?;
        let mut recorded = value.clone();
        recorded.span = span;
        self.record_evaluated(&recorded);
        if let Some(expected) = expected
            && expected != value.ty
        {
            return self.type_mismatch(span, expected, value.ty);
        }
        if self.constant_depth == 0 && self.aggregate_constant(&value) {
            return Some(self.named_static(package_id, name, &value, span));
        }
        self.constant_use(value, expected, span)
    }

    pub(in super::super) fn constant_array_length(
        &mut self,
        source: &ast::Expr,
    ) -> Option<hir::Expr> {
        let previous = std::mem::replace(&mut self.in_array_length, true);
        let value = self.constant_expr(source, None);
        self.in_array_length = previous;
        value
    }

    pub(in super::super) fn constant_expr(
        &mut self,
        source: &ast::Expr,
        expected: Option<crate::semantic::TypeId>,
    ) -> Option<hir::Expr> {
        if matches!(source, ast::Expr::Call { .. }) && self.builtin_name(source) != Some("len") {
            return self.fail(
                source.span(),
                "constant initializer requires a compile-time value",
            );
        }
        self.constant_depth += 1;
        let expr = self.lower_expr(source, expected);
        self.constant_depth -= 1;
        self.evaluate_constant(&expr?, source.span())
    }

    pub(super) fn evaluate_constant(&mut self, expr: &hir::Expr, span: Span) -> Option<hir::Expr> {
        match crate::constant::evaluate(expr, self.types) {
            Ok(value) => {
                self.record_evaluated(&value);
                Some(value)
            }
            Err(message) => {
                let span = match &expr.kind {
                    hir::ExprKind::Unary {
                        op: ast::UnaryOp::Minus,
                        operand,
                    } if matches!(operand.kind, hir::ExprKind::Integer(_)) => operand.span,
                    _ => span,
                };
                self.fail(span, message)
            }
        }
    }
}
