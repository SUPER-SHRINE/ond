//! Built-in map operations. Reads name no place and mutation is statement-only.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn map_types(&self, ty: TypeId) -> Option<(TypeId, TypeId)> {
        match self.types.underlying_kind(ty)? {
            TypeKind::Map { key, value } => Some((*key, *value)),
            _ => None,
        }
    }

    pub(super) fn lower_map_make(
        &mut self,
        ty: TypeId,
        args: &[ast::Expr],
        span: Span,
        lower_size: fn(&mut Self, &ast::Expr, Option<TypeId>) -> Option<hir::Expr>,
    ) -> Option<hir::Expr> {
        let hint = match args {
            [] => None,
            [hint] => Some(Box::new(lower_size(self, hint, Some(TypeId::U32))?)),
            _ => {
                return self.fail(
                    span,
                    "make expects a map type and at most one capacity hint",
                );
            }
        };
        Some(hir::Expr {
            kind: hir::ExprKind::MapMake(hint),
            ty,
            span,
        })
    }

    pub(super) fn lower_map_write(
        &mut self,
        map: hir::Expr,
        key: &ast::Expr,
        value: Option<&ast::Expr>,
        span: Span,
    ) -> Option<hir::Stmt> {
        let Some((key_type, value_type)) = self.map_types(map.ty) else {
            return self.fail(span, "delete requires a map");
        };
        let map = self.finish_value(map)?;
        let key = self.lower_value(key, Some(key_type))?;
        let value = match value {
            Some(value) => Some(self.lower_value(value, Some(value_type))?),
            None => None,
        };
        Some(hir::Stmt::MapWrite {
            map,
            key,
            value,
            span,
        })
    }

    pub(super) fn lower_map_delete(&mut self, source: &ast::Expr) -> Option<hir::Stmt> {
        let ast::Expr::Call { args, span, .. } = source else {
            unreachable!("delete is parsed as a call");
        };
        let [map, key] = args.as_slice() else {
            return self.fail(*span, "delete expects 2 arguments");
        };
        let map = self.lower_expr(map, None)?;
        self.lower_map_write(map, key, None, *span)
    }
}
