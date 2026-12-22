//! Global storage types and initializers; type dependencies do not reorder startup.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    project::PackageId,
    semantic::{TypeId, TypeKind},
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn global_value(
        &mut self,
        package_id: PackageId,
        name: &str,
        span: Span,
    ) -> Option<hir::Expr> {
        let package = self.universe.iter().find(|p| p.id == package_id)?;
        let spec = package.globals.get(name)?;
        if !package.visible_from(spec.span, span) {
            return self.fail(span, package.visibility_error("global", name));
        }
        if self.in_array_length {
            // Its type may need this same length, and a variable cannot contribute
            // to the constant regardless of its type.
            return self.fail(
                span,
                format!(
                    "array length requires a compile-time value (found package variable `{name}`)"
                ),
            );
        }
        let spec = spec.clone();
        let index = spec
            .names
            .iter()
            .position(|candidate| candidate.name == name)?;
        if self.write_target != Some(span) {
            self.reference(span, spec.names[index].span);
        }
        let symbol = super::super::canonical_symbol_name(&package.logical_path, name);
        let key = (package_id, name.to_string());
        if !self.global_stack.insert(key.clone()) {
            return self.fail(
                span,
                format!("global type inference cycle at `{name}`; add an explicit type"),
            );
        }
        // A package initializer cannot capture the local scope of its caller.
        let saved_package = self.package_id;
        let names = std::mem::take(&mut self.names);
        let outer_names = std::mem::take(&mut self.outer_names);
        let captures = std::mem::take(&mut self.captures);
        let constants = std::mem::take(&mut self.constants);
        let in_unsafe = std::mem::take(&mut self.in_unsafe);
        self.package_id = package_id;
        let ty = (|| {
            if let Some(annotation) = &spec.ty {
                return self.resolve_type(annotation);
            }
            if spec.values.is_empty() {
                return self.fail(spec.span, "global without initializer requires a type");
            }
            if spec.values.len() != spec.names.len() {
                return self.fail(spec.span, "global declaration value count mismatch");
            }
            self.global_initializer_type(&spec.values[index])
        })();
        self.in_unsafe = in_unsafe;
        self.package_id = saved_package;
        self.names = names;
        self.outer_names = outer_names;
        self.captures = captures;
        self.constants = constants;
        self.global_stack.remove(&key);
        Some(hir::Expr {
            kind: hir::ExprKind::Global(symbol),
            ty: ty?,
            span,
        })
    }

    fn global_initializer_type(&mut self, source: &ast::Expr) -> Option<TypeId> {
        match source {
            ast::Expr::Composite { ty, elements, span } => {
                self.global_composite_type(ty, elements, *span)
            }
            ast::Expr::MakeSlice { ty, .. } => self.resolve_type(ty),
            ast::Expr::Unary {
                op: ast::UnaryOp::AddrOf,
                expr,
                span,
            } if matches!(expr.as_ref(), ast::Expr::Composite { .. }) => {
                let ty = self.global_initializer_type(expr)?;
                Some(self.types.pointer(ty, *span))
            }
            _ => self
                .lower_global_initializer(source, None)
                .map(|value| value.ty),
        }
    }

    pub(in super::super) fn lower_global(&mut self, spec: &ast::VarSpec) -> hir::VarItem {
        let mut item = hir::VarItem {
            names: spec.names.iter().map(|n| n.name.clone()).collect(),
            globals: Vec::new(),
            initializer: None,
            span: spec.span,
        };
        let explicit = match &spec.ty {
            Some(ty) => match self.resolve_type(ty) {
                Some(ty) => Some(ty),
                None => return item,
            },
            None => None,
        };
        let values = if spec.values.is_empty() {
            Vec::new()
        } else {
            if spec.values.len() != spec.names.len() {
                self.fail::<()>(spec.span, "global declaration value count mismatch");
                return item;
            }
            let mut values = Vec::new();
            for value in &spec.values {
                let Some(value) = self.lower_global_initializer(value, explicit) else {
                    return item;
                };
                values.push(value);
            }
            values
        };
        let value_types = values.iter().map(|value| value.ty).collect::<Vec<_>>();
        for (index, name) in spec.names.iter().enumerate() {
            let Some(ty) = explicit.or_else(|| value_types.get(index).copied()) else {
                self.fail::<()>(spec.span, "global without initializer requires a type");
                return item;
            };
            let global = if name.name == "_" {
                None
            } else {
                let package = self
                    .universe
                    .iter()
                    .find(|p| p.id == self.package_id)
                    .unwrap();
                Some(hir::Global {
                    symbol: super::super::canonical_symbol_name(&package.logical_path, &name.name),
                    ty,
                    initializer: values
                        .get(index)
                        .filter(|value| crate::constant::is_constant(value, self.types))
                        .cloned(),
                    span: name.span,
                })
            };
            item.globals.push(global);
        }
        if !values.is_empty() {
            item.initializer = Some(hir::ValueList::Expressions(values));
        }
        item
    }

    fn lower_global_initializer(
        &mut self,
        source: &ast::Expr,
        expected: Option<TypeId>,
    ) -> Option<hir::Expr> {
        let span = source.span();
        let value = match source {
            ast::Expr::Composite { ty, elements, .. } => {
                let value =
                    self.lower_composite(ty, elements, span, Self::lower_global_initializer)?;
                if crate::constant::is_constant(&value, self.types) {
                    self.evaluate_constant(&value, span)?
                } else {
                    value
                }
            }
            ast::Expr::MakeSlice { ty, args, .. } => {
                self.lower_slice_make(ty, args, span, Self::constant_expr)?
            }
            ast::Expr::Unary {
                op: ast::UnaryOp::AddrOf,
                expr,
                ..
            } => {
                let place = if matches!(expr.as_ref(), ast::Expr::Composite { .. }) {
                    let value = self.lower_global_initializer(expr, None)?;
                    if !matches!(
                        self.types.underlying_kind(value.ty),
                        Some(TypeKind::Array { .. } | TypeKind::Struct(_))
                    ) {
                        return self.fail(
                            expr.span(),
                            "global initializer can take the address of an array or struct literal",
                        );
                    }
                    value
                } else {
                    self.global_address_place(expr)?
                };
                hir::Expr {
                    ty: self.types.pointer(place.ty, span),
                    kind: hir::ExprKind::AddressOf(Box::new(place)),
                    span,
                }
            }
            _ if self.builtin_name(source) == Some("alloc") => {
                self.lower_buffer_alloc(source, true)?
            }
            _ => return self.constant_expr(source, expected),
        };
        let value = self.constant_use(value, expected, span)?;
        self.record_source_expression(source, &value);
        Some(value)
    }

    fn global_address_place(&mut self, source: &ast::Expr) -> Option<hir::Expr> {
        let span = source.span();
        match source {
            ast::Expr::Name(path) => {
                let [base, ..] = path.segments.as_slice() else {
                    return self.fail(span, "global address requires a package-level variable");
                };
                if path.segments.len() == 1
                    || (path.segments.len() == 2
                        && !self.path_starts_with_value(path)
                        && self.imported_package(&base.name, base.span).is_some())
                {
                    // Keep aggregate constants as values, so they cannot be mistaken for globals.
                    self.constant_depth += 1;
                    let value = self.lower_expr(source, None);
                    self.constant_depth -= 1;
                    let value = value?;
                    if matches!(value.kind, hir::ExprKind::Global(_)) {
                        return Some(value);
                    }
                    return self.fail(span, "global address requires a package-level variable");
                }
                let (field, prefix) = path.segments.split_last()?;
                let base = ast::Expr::Name(ast::Path {
                    span: Span::new(span.file, span.start, prefix.last()?.span.end),
                    segments: prefix.to_vec(),
                });
                self.global_address_field(&base, field, span)
            }
            ast::Expr::Selector { base, field, .. } => self.global_address_field(base, field, span),
            ast::Expr::Index { base, index, .. } => {
                let base = self.global_address_place(base)?;
                if !matches!(
                    self.types.underlying_kind(base.ty),
                    Some(TypeKind::Array { .. })
                ) {
                    return self.fail(span, "global address indexing requires a fixed array");
                }
                let index = self.constant_expr(index, None)?;
                self.builtin_index(base, index, span)
            }
            _ => self.fail(
                span,
                "global address requires a package-level variable or its field or array element",
            ),
        }
    }

    fn global_address_field(
        &mut self,
        base: &ast::Expr,
        field: &ast::Ident,
        span: Span,
    ) -> Option<hir::Expr> {
        // A qualifier is resolved by the ordinary selector path, including export checks.
        if let ast::Expr::Name(path) = base
            && let [name] = path.segments.as_slice()
            && !self.path_starts_with_value(path)
            && self.imported_package(&name.name, path.span).is_some()
        {
            return self.global_address_place(&ast::Expr::Name(ast::Path {
                segments: vec![name.clone(), field.clone()],
                span,
            }));
        }
        let base = self.global_address_place(base)?;
        let (index, ty) = self.field(base.ty, &field.name, field.span)?;
        Some(Self::embedded_path(base, &[(index, ty)], span))
    }
}
