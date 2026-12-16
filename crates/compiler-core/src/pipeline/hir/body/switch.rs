//! Switch subjects, folded labels and clause scopes.
use super::BodyLowerer;
use crate::{
    constant::equality_key,
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
};
use std::collections::BTreeSet;

impl BodyLowerer<'_> {
    pub(super) fn lower_switch(
        &mut self,
        source: &ast::SwitchStmt,
        returns: &[TypeId],
    ) -> Option<hir::Stmt> {
        let subject = self.lower_value(&source.subject, None)?;
        if !self.types.supports_value_equality(subject.ty)
            && !matches!(
                self.types.underlying_kind(subject.ty),
                Some(TypeKind::Function(_) | TypeKind::Interface(_))
            )
        {
            return self.fail(subject.span, "switch subject must support builtin equality");
        }

        let mut clauses = Vec::new();
        let mut seen = BTreeSet::new();
        let mut has_default = false;
        for (index, clause) in source.clauses.iter().enumerate() {
            if clause.labels.is_empty() && std::mem::replace(&mut has_default, true) {
                return self.fail(clause.body.span, "duplicate default switch clause");
            }
            let mut labels = Vec::new();
            for label in &clause.labels {
                let value = self.constant_expr(label, Some(subject.ty))?;
                if value.ty != subject.ty {
                    return self.type_mismatch(value.span, subject.ty, value.ty);
                }
                if let Some(key) = equality_key(&value.kind)
                    && !seen.insert(key)
                {
                    return self.fail(label.span(), "duplicate switch case value");
                }
                labels.push(value);
            }
            let (statements, fallthrough) = match clause.body.statements.split_last() {
                Some((ast::Stmt::Fallthrough(span), statements)) => {
                    if index + 1 == source.clauses.len() {
                        return self
                            .fail(*span, "fallthrough is invalid in the final switch clause");
                    }
                    (statements, Some(*span))
                }
                _ => (clause.body.statements.as_slice(), None),
            };
            let body = self.scoped_statements(statements, clause.body.span, returns)?;
            clauses.push(hir::SwitchClause {
                labels,
                body,
                fallthrough,
            });
        }
        Some(hir::Stmt::Switch {
            subject,
            clauses,
            span: source.span,
        })
    }
}
