//! Addressability, pointer dereferences, fields and checked indexing.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn read_only_target(&self, source: &ast::Expr) -> bool {
        match source {
            ast::Expr::Literal(ast::Literal::String(_, _)) => true,
            ast::Expr::Name(path) => {
                let Some(first) = path.segments.first() else {
                    return false;
                };
                if self.constants.contains_key(&first.name) {
                    return true;
                }
                if self.has_local(&first.name) {
                    return false;
                }
                if self
                    .universe
                    .iter()
                    .find(|package| package.id == self.package_id)
                    .is_some_and(|package| package.constants.contains_key(&first.name))
                {
                    return true;
                }
                if let Some(member) = path.segments.get(1)
                    && let Some(package_id) = self.imported_package(&first.name, path.span)
                {
                    return self
                        .universe
                        .iter()
                        .find(|package| package.id == package_id)
                        .is_some_and(|package| package.constants.contains_key(&member.name));
                }
                false
            }
            ast::Expr::Selector { base, field, .. } => {
                if let ast::Expr::Name(path) = base.as_ref()
                    && path.segments.len() == 1
                    && !self.has_local(&path.segments[0].name)
                    && !self.constants.contains_key(&path.segments[0].name)
                    && let Some(package_id) =
                        self.imported_package(&path.segments[0].name, path.span)
                {
                    return self
                        .universe
                        .iter()
                        .find(|package| package.id == package_id)
                        .is_some_and(|package| package.constants.contains_key(&field.name));
                }
                self.read_only_target(base)
            }
            ast::Expr::Index { base, .. } => self.read_only_target(base),
            ast::Expr::Unary {
                op: ast::UnaryOp::Deref,
                expr,
                ..
            } => self.read_only_target(expr),
            _ => false,
        }
    }

    pub(super) fn is_buffer_element(&self, expr: &hir::Expr) -> bool {
        matches!(&expr.kind, hir::ExprKind::Index { base, .. }
            if self.types.underlying_id(base.ty) == Some(TypeId::BUFFER))
    }

    pub(super) fn is_raw_place(&self, expr: &hir::Expr) -> bool {
        match &expr.kind {
            hir::ExprKind::Dereference(pointer) | hir::ExprKind::Index { base: pointer, .. } => {
                self.types.is_raw_pointer(pointer.ty)
            }
            _ => false,
        }
    }

    pub(super) fn require_raw_access(&mut self, pointee: TypeId, span: Span) -> Option<()> {
        self.require_unsafe(span)?;
        if self.types.is_raw_memory_scalar(pointee) {
            Some(())
        } else {
            self.fail(
                span,
                "raw pointer access requires an 8-, 16-, or 32-bit scalar pointee",
            )
        }
    }

    pub(super) fn addressable(&self, expr: &hir::Expr) -> bool {
        match &expr.kind {
            hir::ExprKind::Local(local) => !self.non_addressable_locals.contains(local),
            hir::ExprKind::Global(_) | hir::ExprKind::Dereference(_) => true,
            hir::ExprKind::Field { base, .. } => self.addressable(base),
            hir::ExprKind::Index { base, .. } => match self.types.underlying_kind(base.ty) {
                Some(TypeKind::Pointer(_) | TypeKind::RawPointer(_) | TypeKind::Slice(_)) => true,
                Some(TypeKind::Array { .. }) => self.addressable(base),
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn lower_target(&mut self, source: &ast::Expr, read: bool) -> Option<hir::Expr> {
        let direct = match source {
            ast::Expr::Name(path) => match path.segments.len() {
                1 => true,
                2 => {
                    !self.path_starts_with_value(path)
                        && self
                            .imported_package(&path.segments[0].name, path.span)
                            .is_some()
                }
                _ => false,
            },
            ast::Expr::Selector { base, .. } => matches!(base.as_ref(), ast::Expr::Name(path)
                if path.segments.len() == 1 && !self.path_starts_with_value(path)
                    && self.imported_package(&path.segments[0].name, path.span).is_some()),
            _ => false,
        };
        let previous = self.write_target.replace(source.span());
        if read || !direct {
            self.write_target = previous;
        }
        let result = self.lower_expr(source, None);
        self.write_target = previous;
        let value = result?;
        if read && matches!(value.kind, hir::ExprKind::MapLookup { .. }) {
            return self.fail(source.span(), "map index requires plain assignment");
        }
        if !self.addressable(&value) && !self.is_buffer_element(&value) {
            return self.fail(
                source.span(),
                "assignment target is not addressable (string bytes and captures are read-only)",
            );
        }
        Some(value)
    }

    pub(super) fn capture_compound_index_base(&mut self, target: &mut hir::Expr) {
        let hir::ExprKind::Index { base, .. } = &mut target.kind else {
            return;
        };
        let mut place = base.as_ref();
        while matches!(
            self.types.underlying_kind(place.ty),
            Some(TypeKind::Array { .. } | TypeKind::Struct(_))
        ) {
            match &place.kind {
                hir::ExprKind::Dereference(pointer)
                | hir::ExprKind::Index { base: pointer, .. }
                    if matches!(
                        self.types.underlying_kind(pointer.ty),
                        Some(TypeKind::Pointer(_))
                    ) =>
                {
                    // Capture the array's storage and check the managed reference
                    // before the outer index expression is evaluated.
                    let ty = base.ty;
                    let span = base.span;
                    let address = hir::Expr {
                        kind: hir::ExprKind::AddressOf(base.clone()),
                        ty: self.types.pointer(ty, span),
                        span,
                    };
                    base.kind = hir::ExprKind::Dereference(Box::new(address));
                    return;
                }
                hir::ExprKind::Field { base, .. } | hir::ExprKind::Index { base, .. } => {
                    place = base
                }
                _ => return,
            }
        }
    }

    pub(super) fn field(&mut self, ty: TypeId, name: &str, span: Span) -> Option<(u32, TypeId)> {
        let Some(TypeKind::Struct(structure)) = self.types.underlying_kind(ty) else {
            return self.fail(span, "field access requires a struct");
        };
        let Some((index, field)) = structure
            .fields
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == name)
        else {
            return self.fail(span, format!("unknown struct field `{name}`"));
        };
        if field
            .private_owner
            .is_some_and(|owner| owner != self.package_id)
        {
            return self.fail(span, format!("field `{name}` is not exported"));
        }
        Some((index as u32, field.ty))
    }

    pub(super) fn lower_field(
        &mut self,
        mut base: hir::Expr,
        name: &str,
        span: Span,
    ) -> Option<hir::Expr> {
        if let Some(TypeKind::Pointer(pointee)) = self.types.underlying_kind(base.ty) {
            base = hir::Expr {
                ty: *pointee,
                span: base.span,
                kind: hir::ExprKind::Dereference(Box::new(base)),
            };
        }
        let (index, ty) = self.field(base.ty, name, span)?;
        Some(Self::embedded_path(base, &[(index, ty)], span))
    }

    pub(super) fn lower_index(
        &mut self,
        source: &ast::Expr,
        index: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let base = self.lower_expr(source, None)?;
        if let Some((key, value)) = self.map_types(base.ty) {
            let key = self.lower_value(index, Some(key))?;
            return Some(hir::Expr {
                kind: hir::ExprKind::MapLookup {
                    map: Box::new(self.finish_value(base)?),
                    key: Box::new(key),
                },
                ty: value,
                span,
            });
        }
        if self.types.is_raw_pointer(base.ty)
            || self.types.underlying_id(base.ty) == Some(TypeId::BUFFER)
        {
            let index = self.lower_value(index, Some(TypeId::U32))?;
            return self.builtin_index(base, index, span);
        }
        let expected = (super::expressions::contextual_literal(index)
            && matches!(
                self.types.underlying_kind(base.ty),
                Some(TypeKind::Slice(_) | TypeKind::String)
            ))
        .then_some(TypeId::U32);
        let index = self.lower_value(index, expected)?;
        self.builtin_index(base, index, span)
    }

    pub(super) fn builtin_index_type(&self, base: TypeId) -> Option<(TypeId, Option<u32>)> {
        match self.types.underlying_kind(base)? {
            TypeKind::Array { length, element } => Some((*element, Some(*length))),
            TypeKind::Pointer(pointee) => match self.types.underlying_kind(*pointee)? {
                TypeKind::Array { length, element } => Some((*element, Some(*length))),
                _ => None,
            },
            TypeKind::RawPointer(element) | TypeKind::Slice(element) => Some((*element, None)),
            TypeKind::String | TypeKind::Buffer => Some((TypeId::U8, None)),
            _ => None,
        }
    }

    pub(super) fn builtin_index(
        &mut self,
        base: hir::Expr,
        index: hir::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let Some((ty, length)) = self.builtin_index_type(base.ty) else {
            return self.fail(
                span,
                "indexing requires an array, slice, string, buffer, pointer to array, or raw pointer",
            );
        };
        let slice = matches!(
            self.types.underlying_kind(base.ty),
            Some(TypeKind::Slice(_) | TypeKind::String)
        );
        if length.is_none() {
            if self.types.is_raw_pointer(base.ty) {
                self.require_raw_access(ty, span)?;
            }
            if index.ty != TypeId::U32 {
                return self.type_mismatch(index.span, TypeId::U32, index.ty);
            }
        }
        if !self.types.is_integer(index.ty) {
            return self.fail(index.span, "index must be an integer");
        }
        if let Some(length) = length
            .or_else(|| slice.then(|| super::slices::known_length(&base)).flatten())
            .filter(|_| !self.defer_value_evaluation)
        {
            if let Some(value) = self.constant_index(&index)? {
                if value >= u64::from(length) {
                    return self.fail(index.span, "constant index out of bounds");
                }
            }
        }
        Some(hir::Expr {
            kind: hir::ExprKind::Index {
                base: Box::new(base),
                index: Box::new(index),
            },
            ty,
            span,
        })
    }

    pub(super) fn constant_index(&mut self, expr: &hir::Expr) -> Option<Option<u64>> {
        if !crate::constant::is_constant(expr, self.types) {
            return Some(None);
        }
        match crate::constant::evaluate(expr, self.types) {
            Ok(hir::Expr {
                kind: hir::ExprKind::Integer(value),
                ..
            }) => Some(Some(value)),
            Ok(_) => self.fail(expr.span, "index must be an integer constant"),
            Err(message) => self.fail(expr.span, message),
        }
    }
}
