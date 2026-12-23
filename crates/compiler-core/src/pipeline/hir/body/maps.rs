//! Built-in map operations. Reads name no place and mutation is statement-only.
use super::BodyLowerer;
use crate::{
    constant::{equality_key, evaluate},
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};
use std::collections::BTreeSet;

impl BodyLowerer<'_> {
    pub(super) fn lower_map_literal(
        &mut self,
        ty: TypeId,
        (key_type, value_type): (TypeId, TypeId),
        elements: &[ast::CompositeElement],
        span: Span,
        lower_element: fn(&mut Self, &ast::Expr, Option<TypeId>) -> Option<hir::Expr>,
    ) -> Option<hir::Expr> {
        if self.constant_depth != 0 {
            return self.fail(span, "map literal requires a runtime value");
        }
        if !self.types.supports_value_equality(key_type) {
            return self.fail(span, "map key type must support builtin equality");
        }
        if u32::try_from(elements.len()).is_err() {
            return self.fail(span, "map literal has too many entries");
        }
        let mut entries = Vec::with_capacity(elements.len());
        let mut seen = BTreeSet::new();
        for element in elements {
            let Some(source_key) = &element.key else {
                return self.fail(element.span, "map literal entry requires a key");
            };
            // Some value contexts fold a short circuit with a nonconstant operand
            // or substitute zero for a skipped invalid value. Neither forms a key constant.
            let previous = std::mem::take(&mut self.discarded_constant_input);
            let key = lower_element(self, source_key, Some(key_type));
            let discarded = std::mem::replace(&mut self.discarded_constant_input, previous);
            let key = key?;
            if !discarded
                && let Ok(folded) = evaluate(&self.static_source_value(&key), self.types)
                && let Some(identity) = equality_key(&folded.kind)
                && !seen.insert(identity)
            {
                return self.fail(source_key.span(), "duplicate constant key in map literal");
            }
            let value = lower_element(self, &element.value, Some(value_type))?;
            entries.push((key, value));
        }
        Some(hir::Expr {
            kind: hir::ExprKind::MapLiteral(entries),
            ty,
            span,
        })
    }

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
