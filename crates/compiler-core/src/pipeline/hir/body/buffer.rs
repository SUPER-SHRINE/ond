//! Builtin buffer construction and free operands.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::TypeId,
};

impl BodyLowerer<'_> {
    pub(super) fn lower_buffer_alloc(
        &mut self,
        source: &ast::Expr,
        initializer: bool,
    ) -> Option<hir::Expr> {
        let ast::Expr::Call { args, span, .. } = source else {
            unreachable!("alloc is parsed as a call")
        };
        let [size] = args.as_slice() else {
            return self.fail(*span, "alloc expects one argument");
        };
        let size = if initializer {
            self.constant_expr(size, Some(TypeId::U32))?
        } else {
            self.lower_value(size, Some(TypeId::U32))?
        };
        Some(hir::Expr {
            kind: hir::ExprKind::BufferAlloc(Box::new(size)),
            ty: TypeId::BUFFER,
            span: *span,
        })
    }

    pub(super) fn lower_buffer_free(&mut self, source: &ast::Expr) -> Option<hir::Expr> {
        let ast::Expr::Call { args, span, .. } = source else {
            unreachable!("free is parsed as a call")
        };
        let [handle] = args.as_slice() else {
            return self.fail(*span, "free expects one argument");
        };
        self.lower_value(handle, Some(TypeId::BUFFER))
    }
}
