//! Mandatory constant evaluation at value boundaries, not an optimization pass.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::TypeId,
};

impl BodyLowerer<'_> {
    pub(super) fn short_circuit_result(&self, op: ast::BinaryOp, lhs: &hir::Expr) -> Option<bool> {
        if !matches!(op, ast::BinaryOp::AndAnd | ast::BinaryOp::OrOr) {
            return None;
        }
        let value = crate::constant::evaluate(&self.static_source_value(lhs), self.types).ok()?;
        match (op, value.kind) {
            (ast::BinaryOp::AndAnd, hir::ExprKind::Bool(false)) => Some(false),
            (ast::BinaryOp::OrOr, hir::ExprKind::Bool(true)) => Some(true),
            _ => None,
        }
    }

    pub(super) fn lower_value(
        &mut self,
        source: &ast::Expr,
        expected: Option<TypeId>,
    ) -> Option<hir::Expr> {
        let value = self.lower_expr(source, expected)?;
        self.finish_value(value)
    }

    pub(super) fn finish_value(&mut self, mut value: hir::Expr) -> Option<hir::Expr> {
        if self.defer_value_evaluation {
            return Some(value);
        }
        let semantic = self.static_source_value(&value);
        // Evaluate the whole constant subtree before checking its result type.
        // Checking each arithmetic node would incorrectly reject (250 + 10) - 10:u8.
        if crate::constant::is_constant(&semantic, self.types) {
            return match crate::constant::evaluate(&semantic, self.types) {
                Ok(folded) => {
                    self.record_evaluated(&folded);
                    // Keep static aggregate storage as the value source so MIR
                    // can snapshot it for copies and by-value arguments.
                    if self.readonly_static_aggregate_root(&value) {
                        Some(value)
                    } else {
                        Some(folded)
                    }
                }
                Err(message) => {
                    let span = match &value.kind {
                        hir::ExprKind::Unary {
                            op: ast::UnaryOp::Minus,
                            operand,
                        } if matches!(operand.kind, hir::ExprKind::Integer(_)) => operand.span,
                        _ => value.span,
                    };
                    self.fail(span, message)
                }
            };
        }
        // Value contexts may contain calls on the skipped branch. Preserve them
        // in constant declarations until the separate eligibility check.
        if let hir::ExprKind::Binary { op, lhs, .. } = &value.kind {
            if let Some(result) = self.short_circuit_result(*op, lhs) {
                if self.constant_depth == 0 {
                    self.discarded_constant_input = true;
                    value.kind = hir::ExprKind::Bool(result);
                }
                return Some(value);
            }
        }
        // A runtime expression can contain independent constant operands. Never
        // propagate a local/global's initializer: those operations must still wrap.
        let mut finish = |operand: &mut Box<hir::Expr>| -> Option<()> {
            **operand = self.finish_value((**operand).clone())?;
            Some(())
        };
        match &mut value.kind {
            hir::ExprKind::Unary { operand, .. }
            | hir::ExprKind::Cast { value: operand }
            | hir::ExprKind::BitCast { value: operand }
            | hir::ExprKind::InterfacePack { value: operand, .. }
            | hir::ExprKind::InterfaceNarrow(operand)
            | hir::ExprKind::InterfaceMethod {
                receiver: operand, ..
            }
            | hir::ExprKind::Dereference(operand) => finish(operand)?,
            hir::ExprKind::Binary { lhs, rhs, .. } => {
                finish(lhs)?;
                finish(rhs)?;
            }
            hir::ExprKind::Field { base, .. } => finish(base)?,
            hir::ExprKind::Index { base, index } => {
                finish(base)?;
                finish(index)?;
            }
            hir::ExprKind::Call(call) => {
                finish(&mut call.callee)?;
                for argument in &mut call.arguments {
                    *argument = self.finish_value(argument.clone())?;
                }
            }
            hir::ExprKind::Composite(elements) => {
                for (_, element) in elements {
                    *element = self.finish_value(element.clone())?;
                }
            }
            // Keep places intact: evaluation must not turn an lvalue into an rvalue.
            _ => {}
        }
        Some(value)
    }

    fn readonly_static_aggregate_root(&self, value: &hir::Expr) -> bool {
        if !self.aggregate_constant(value) {
            return false;
        }
        match &value.kind {
            hir::ExprKind::Global(symbol) => self.static_values.contains_key(symbol),
            hir::ExprKind::Field { base, .. } | hir::ExprKind::Index { base, .. } => {
                self.readonly_static_aggregate_root(base)
            }
            _ => false,
        }
    }

    // Readonly static storage retains the value of its source constant. Resolve
    // that value before the ordinary folding boundary, while preserving places.
    pub(super) fn static_source_value(&self, value: &hir::Expr) -> hir::Expr {
        use hir::ExprKind as E;
        let mut value = value.clone();
        let recurse = |value: &mut Box<hir::Expr>| **value = self.static_source_value(value);
        match &mut value.kind {
            E::Global(symbol) => {
                if let Some(source) = self.static_values.get(symbol) {
                    return hir::Expr {
                        span: value.span,
                        ..source.clone()
                    };
                }
            }
            E::Composite(elements) => {
                for (_, element) in elements {
                    *element = self.static_source_value(element);
                }
            }
            E::Unary { operand, .. }
            | E::Cast { value: operand }
            | E::BitCast { value: operand }
            | E::EvaluatedLength { value: operand, .. } => recurse(operand),
            E::SliceMeasure {
                slice,
                capacity: false,
            } if matches!(
                self.types.underlying_kind(slice.ty),
                Some(crate::semantic::TypeKind::String)
            ) =>
            {
                recurse(slice);
            }
            E::SliceRange { base, lo, hi }
                if matches!(
                    self.types.underlying_kind(base.ty),
                    Some(crate::semantic::TypeKind::String)
                ) =>
            {
                recurse(base);
                recurse(lo);
                recurse(hi);
            }
            E::Binary { lhs, rhs, .. } => {
                recurse(lhs);
                recurse(rhs);
            }
            E::Field { base, .. } => recurse(base),
            E::Index { base, index } => {
                recurse(base);
                recurse(index);
            }
            _ => {}
        }
        value
    }
}
