//! Startup destinations already hold zero values. Evaluate explicit leaves
//! before committing them, without a stack copy of the aggregate.
use super::FunctionBuilder;
use crate::{ir::hir, mir::*, source::Span};

type Write = (Place, ValueId, Span);

impl FunctionBuilder<'_> {
    pub(super) fn lower_initializer(&mut self, body: &hir::Block) -> Option<()> {
        for statement in &body.statements {
            let hir::Stmt::Assign {
                targets,
                values: hir::ValueList::Expressions(values),
                ..
            } = statement
            else {
                return None;
            };
            let ([target], [value]) = (targets.as_slice(), values.as_slice()) else {
                return None;
            };
            let destination = match target {
                Some(target) => Some(self.lower_place(target)?),
                None => None,
            };
            let mut writes = Vec::new();
            self.lower_initializer_values(value, destination, &mut writes)?;
            self.write_initializer_values(writes);
        }
        Some(())
    }

    pub(super) fn lower_literal_referent(&mut self, value: &hir::Expr) -> Option<Place> {
        let place = self.temporary(value.ty, value.span);
        let mut writes = Vec::new();
        self.lower_initializer_values(value, Some(place.clone()), &mut writes)?;
        let PlaceBase::Local(local) = place.base else {
            unreachable!()
        };
        self.emit_effect(InstructionKind::LocalStorageLive(local), value.span);
        self.write_initializer_values(writes);
        Some(place)
    }

    fn lower_initializer_values(
        &mut self,
        value: &hir::Expr,
        destination: Option<Place>,
        writes: &mut Vec<Write>,
    ) -> Option<()> {
        match &value.kind {
            hir::ExprKind::Zero | hir::ExprKind::Nil => {}
            hir::ExprKind::Composite(elements) => {
                for (index, element) in elements {
                    let place = match &destination {
                        Some(place) => {
                            Some(self.composite_element(place.clone(), *index, element)?)
                        }
                        None => None,
                    };
                    self.lower_initializer_values(element, place, writes)?;
                }
            }
            _ => {
                let result = self.lower_expr(value)?;
                if let Some(place) = destination {
                    writes.push((place, result, value.span));
                }
            }
        }
        Some(())
    }

    fn write_initializer_values(&mut self, writes: Vec<Write>) {
        for (place, value, span) in writes {
            self.store_value(place, value, span);
        }
    }
}
