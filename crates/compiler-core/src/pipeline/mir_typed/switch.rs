//! Switch dispatch and source-order clause transfers using ordinary MIR edges.
use super::{FunctionBuilder, edge, select_binary_op};
use crate::{
    ir::{ast, hir},
    mir,
    source::Span,
};

impl FunctionBuilder<'_> {
    pub(super) fn lower_switch(
        &mut self,
        subject: &hir::Expr,
        clauses: &[hir::SwitchClause],
        span: Span,
    ) -> Option<()> {
        let lhs = self.lower_expr(subject)?;
        let exit = self.new_block(span);
        let bodies = clauses
            .iter()
            .map(|clause| self.new_block(clause.body.span))
            .collect::<Vec<_>>();
        let mut fallback = exit;
        let string = matches!(
            self.types.underlying_kind(subject.ty),
            Some(mir::TypeKind::String)
        );
        for (clause, target) in clauses.iter().zip(&bodies) {
            if clause.labels.is_empty() {
                fallback = *target;
            }
            for label in &clause.labels {
                let rhs = self.lower_expr(label)?;
                let comparison = if string {
                    mir::InstructionKind::StringEqual { lhs, rhs }
                } else {
                    mir::InstructionKind::Binary {
                        op: select_binary_op(self.types, ast::BinaryOp::Eq, subject.ty)?,
                        lhs,
                        rhs,
                        overflow: mir::OverflowBehavior::Wrap,
                    }
                };
                let condition = self.emit_value(mir::TypeId::BOOL, comparison, label.span);
                let next_test = self.new_block(label.span);
                self.terminate(
                    mir::TerminatorKind::Branch {
                        condition,
                        then_edge: edge(*target),
                        else_edge: edge(next_test),
                    },
                    label.span,
                );
                self.current = Some(next_test);
            }
        }
        self.jump(fallback, span);

        let mut reaches_exit = fallback == exit;
        for (index, clause) in clauses.iter().enumerate() {
            self.current = Some(bodies[index]);
            self.lower_block(&clause.body)?;
            if let Some(fallthrough) = clause.fallthrough {
                self.jump(bodies[index + 1], fallthrough);
            } else {
                reaches_exit |= self.current.is_some();
                self.jump(exit, clause.body.span);
            }
        }
        self.current = reaches_exit.then_some(exit);
        Some(())
    }
}
