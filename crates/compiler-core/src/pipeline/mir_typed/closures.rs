//! A named function value points to an entry that accepts the hidden environment word.
use super::FunctionBuilder;
use crate::{ir::hir, mir, source::Span};

impl FunctionBuilder<'_> {
    pub(super) fn named_function_value(
        &mut self,
        target: &str,
        signature: &mir::FunctionType,
        ty: mir::TypeId,
        span: Span,
    ) -> mir::InstructionKind {
        let symbol = format!(
            "{}.\u{1f}function-value.{}",
            self.function_name, self.next_instruction
        );
        let adapter_signature = mir::environment_signature(signature);
        let parameters = adapter_signature
            .parameters
            .into_iter()
            .enumerate()
            .map(|(index, ty)| hir::Parameter {
                name: format!("arg{index}"),
                ty,
                span,
            })
            .collect::<Vec<_>>();
        let locals = parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| hir::Local {
                id: hir::LocalId(index as u32),
                name: parameter.name.clone(),
                ty: parameter.ty,
                kind: hir::LocalKind::Parameter,
                span,
            })
            .collect::<Vec<_>>();
        let call = hir::Call {
            callee: Box::new(hir::Expr {
                kind: hir::ExprKind::Function(target.to_owned()),
                ty,
                span,
            }),
            signature: signature.clone(),
            arguments: locals[1..]
                .iter()
                .map(|local| hir::Expr {
                    kind: hir::ExprKind::Local(local.id),
                    ty: local.ty,
                    span,
                })
                .collect(),
            span,
        };
        let statement = if signature.returns.is_empty() {
            hir::Stmt::Call(call)
        } else {
            hir::Stmt::Return {
                values: hir::ValueList::Call(call),
                span,
            }
        };
        self.adapters.push(hir::FuncItem {
            name: symbol.clone(),
            canonical_name: symbol.clone(),
            receiver: None,
            signature: hir::Signature {
                parameters,
                returns: signature.returns.clone(),
                variadic: signature.variadic,
                span,
            },
            body: hir::Body::Typed(hir::TypedBody {
                locals,
                block: hir::Block {
                    statements: vec![statement],
                    span,
                },
                epilogue: None,
                named_results: Default::default(),
            }),
            span,
        });
        mir::InstructionKind::Constant(mir::Constant::Function {
            symbol,
            signature: signature.clone(),
            ty,
        })
    }
}
