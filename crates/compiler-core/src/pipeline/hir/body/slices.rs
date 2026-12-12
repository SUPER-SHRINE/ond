//! Slice construction, bounds typing and append operands.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};

fn integer(expr: &hir::Expr) -> Option<u32> {
    match expr.kind {
        hir::ExprKind::Integer(bits) => u32::try_from(bits).ok(),
        hir::ExprKind::Zero => Some(0),
        _ => None,
    }
}

fn appended_count(values: &[hir::Expr], spread: bool) -> Option<u32> {
    if spread {
        known_length(values.first()?)
    } else {
        u32::try_from(values.len()).ok()
    }
}

pub(super) fn known_length(expr: &hir::Expr) -> Option<u32> {
    match &expr.kind {
        hir::ExprKind::Zero => Some(0),
        hir::ExprKind::StringBytes(bytes) => u32::try_from(bytes.len()).ok(),
        hir::ExprKind::SliceMake { length, .. } => integer(length),
        hir::ExprKind::SliceRange { lo, hi, .. } => integer(hi)?.checked_sub(integer(lo)?),
        hir::ExprKind::SliceAppend {
            slice,
            values,
            spread,
        } => known_length(slice)?.checked_add(appended_count(values, *spread)?),
        hir::ExprKind::Cast { value } => known_length(value),
        _ => None,
    }
}

impl BodyLowerer<'_> {
    pub(super) fn slice_element(&mut self, ty: TypeId, span: Span) -> Option<TypeId> {
        if let Some(TypeKind::Slice(element)) = self.types.underlying_kind(ty) {
            Some(*element)
        } else {
            self.fail(span, "slice type required")
        }
    }

    fn check_slice_size(
        &mut self,
        element: TypeId,
        capacity: Option<u32>,
        span: Span,
    ) -> Option<()> {
        let size = match self.types.size_align(element) {
            Ok((size, _)) => size,
            Err(message) => return self.fail(span, message),
        };
        if !self.defer_value_evaluation && capacity.is_some_and(|n| n.checked_mul(size).is_none()) {
            return self.fail(span, "slice allocation size overflow");
        }
        Some(())
    }

    pub(super) fn lower_slice_make(
        &mut self,
        source: &ast::Type,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Expr> {
        let ty = self.resolve_type(source)?;
        if self.map_types(ty).is_some() {
            return self.lower_map_make(ty, args, span);
        }
        let [length, remaining @ ..] = args else {
            return self.fail(
                span,
                "make expects a slice type, length, and optional capacity",
            );
        };
        if remaining.len() > 1 {
            return self.fail(
                span,
                "make expects a slice type, length, and optional capacity",
            );
        }
        let element = self.slice_element(ty, span)?;
        let length = self.lower_value(length, Some(TypeId::U32))?;
        let capacity = match remaining {
            [capacity] => Some(self.lower_value(capacity, Some(TypeId::U32))?),
            _ => None,
        };
        let known_capacity = integer(capacity.as_ref().unwrap_or(&length));
        if !self.defer_value_evaluation
            && integer(&length)
                .zip(known_capacity)
                .is_some_and(|(len, cap)| len > cap)
        {
            return self.fail(span, "slice length exceeds capacity");
        }
        self.check_slice_size(element, known_capacity.or_else(|| integer(&length)), span)?;
        Some(hir::Expr {
            kind: hir::ExprKind::SliceMake {
                length: Box::new(length),
                capacity: capacity.map(Box::new),
            },
            ty,
            span,
        })
    }

    pub(super) fn lower_slice_range(
        &mut self,
        base: &ast::Expr,
        lo: &ast::Expr,
        hi: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let base = self.lower_value(base, None)?;
        if !matches!(self.types.underlying_kind(base.ty), Some(TypeKind::String)) {
            self.slice_element(base.ty, base.span)?;
        }
        let lo = self.lower_value(lo, Some(TypeId::U32))?;
        let hi = self.lower_value(hi, Some(TypeId::U32))?;
        if !self.defer_value_evaluation
            && (integer(&lo)
                .zip(integer(&hi))
                .is_some_and(|(lo, hi)| lo > hi)
                || known_length(&base).is_some_and(|len| {
                    [integer(&lo), integer(&hi)]
                        .into_iter()
                        .flatten()
                        .any(|end| end > len)
                }))
        {
            return self.fail(span, "constant slice range out of bounds");
        }
        Some(hir::Expr {
            ty: base.ty,
            kind: hir::ExprKind::SliceRange {
                base: Box::new(base),
                lo: Box::new(lo),
                hi: Box::new(hi),
            },
            span,
        })
    }

    pub(super) fn lower_slice_literal(
        &mut self,
        ty: TypeId,
        element: TypeId,
        elements: &[ast::CompositeElement],
        span: Span,
    ) -> Option<hir::Expr> {
        let values = elements
            .iter()
            .map(|item| {
                if item.key.is_some() {
                    return self.fail(item.span, "slice literals require positional elements");
                }
                self.lower_value(&item.value, Some(element))
            })
            .collect::<Option<_>>()?;
        self.pack_slice(ty, element, values, span)
    }

    pub(super) fn pack_slice(
        &mut self,
        ty: TypeId,
        element: TypeId,
        values: Vec<hir::Expr>,
        span: Span,
    ) -> Option<hir::Expr> {
        let zero = hir::Expr {
            ty,
            kind: hir::ExprKind::Zero,
            span,
        };
        if values.is_empty() {
            return Some(zero);
        }
        self.slice_append(zero, element, values, false, span)
    }

    pub(super) fn lower_slice_builtin(&mut self, source: &ast::Expr) -> Option<hir::Expr> {
        let ast::Expr::Call { args, span, .. } = source else {
            return None;
        };
        let [base, rest @ ..] = args.as_slice() else {
            return self.fail(*span, "slice builtin requires a slice operand");
        };
        let slice = self.lower_value(base, None)?;
        let element = self.slice_element(slice.ty, slice.span)?;
        if self.builtin_name(source)? == "cap" {
            if !rest.is_empty() {
                return self.fail(*span, "cap expects 1 argument");
            }
            return Some(hir::Expr {
                kind: hir::ExprKind::SliceMeasure {
                    slice: Box::new(slice),
                    capacity: true,
                },
                ty: TypeId::U32,
                span: *span,
            });
        }
        if let [ast::Expr::Spread(value, _)] = rest {
            let value = self.lower_value(value, None)?;
            if self.slice_element(value.ty, value.span)? != element {
                return self.fail(
                    value.span,
                    "append spread requires identical slice element types",
                );
            }
            return self.slice_append(slice, element, vec![value], true, *span);
        }
        if rest.is_empty()
            || rest
                .iter()
                .any(|item| matches!(item, ast::Expr::Spread(..)))
        {
            return self.fail(
                *span,
                "append expects element arguments or one spread argument",
            );
        }
        let values = rest
            .iter()
            .map(|item| self.lower_value(item, Some(element)))
            .collect::<Option<_>>()?;
        self.slice_append(slice, element, values, false, *span)
    }

    fn slice_append(
        &mut self,
        slice: hir::Expr,
        element: TypeId,
        values: Vec<hir::Expr>,
        spread: bool,
        span: Span,
    ) -> Option<hir::Expr> {
        let count = appended_count(&values, spread);
        let needed = match known_length(&slice).zip(count) {
            Some((len, count)) if !self.defer_value_evaluation => match len.checked_add(count) {
                Some(cap) => Some(cap),
                None => return self.fail(span, "slice capacity overflow"),
            },
            _ => count,
        };
        self.check_slice_size(element, needed, span)?;
        Some(hir::Expr {
            ty: slice.ty,
            kind: hir::ExprKind::SliceAppend {
                slice: Box::new(slice),
                values,
                spread,
            },
            span,
        })
    }
}
