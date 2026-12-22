//! Deferred calls are snapshots in a per-invocation, heap-linked LIFO list.
use super::{
    BodyLowerer,
    closures::{declare, deref, environment_parameter, environment_record, field, local},
};
use crate::{
    ir::{ast, hir},
    semantic::{FunctionType, TypeId, TypeKind},
    source::Span,
};

#[derive(Clone)]
pub(super) struct DeferState {
    head: hir::Expr,
    node: TypeId,
    thunk: TypeId,
    pub(super) epilogue: hir::Block,
}

impl BodyLowerer<'_> {
    pub(super) fn lower_defer(&mut self, statement: &ast::DeferStmt) -> Option<hir::Stmt> {
        let span = statement.span;
        let (call, arguments) = if self.builtin_name(&statement.call) == Some("free") {
            (None, vec![self.lower_buffer_free(&statement.call)?])
        } else {
            let mut call = self.lower_call(&statement.call)?;
            let arguments = std::mem::take(&mut call.arguments);
            (Some(call), arguments)
        };
        let state = match &self.defer_state {
            Some(state) => state.clone(),
            None => {
                let state = self.defer_state(span)?;
                self.defer_state = Some(state.clone());
                state
            }
        };
        let callee = call.as_ref().and_then(|call| match &call.callee.kind {
            hir::ExprKind::Function(_) => None,
            hir::ExprKind::InterfaceMethod { receiver, .. } => Some(receiver.as_ref().clone()),
            _ => Some(call.callee.as_ref().clone()),
        });
        let capture_callee = callee.is_some();
        let values = callee.into_iter().chain(arguments).collect::<Vec<_>>();
        let environment = (!values.is_empty())
            .then(|| self.capture_record(values.iter().map(|value| value.ty).collect(), span));
        let mut snapshots = environment
            .map(|environment| {
                let record = environment_record(hir::LocalId(0), environment, self.types, span);
                values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| field(record.clone(), index, value.ty, span))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter();
        let action = if let Some(mut call) = call {
            if capture_callee {
                let snapshot = snapshots.next()?;
                match &mut call.callee.kind {
                    hir::ExprKind::InterfaceMethod { receiver, .. } => **receiver = snapshot,
                    _ => *call.callee = snapshot,
                }
            }
            call.arguments = snapshots.collect();
            hir::Stmt::Call(call)
        } else {
            hir::Stmt::BufferFree {
                handle: snapshots.next()?,
                span: statement.call.span(),
            }
        };
        let symbol = self.closure_symbol("defer", span)?;
        let parameter = environment_parameter(span);
        let body = hir::TypedBody {
            locals: vec![hir::Local {
                id: hir::LocalId(0),
                name: parameter.name.clone(),
                ty: parameter.ty,
                kind: hir::LocalKind::Parameter,
                span,
            }],
            block: hir::Block {
                statements: vec![action],
                span,
            },
            epilogue: None,
            named_results: Default::default(),
        };
        self.add_generated_function(
            symbol.clone(),
            hir::Signature {
                parameters: vec![parameter],
                returns: Vec::new(),
                variadic: false,
                span,
            },
            body,
            span,
        );
        let thunk = self.closure(symbol, state.thunk, environment, values, span);
        let node = self.box_record(state.node, vec![state.head.clone(), thunk], span);
        Some(assign(state.head, node, span))
    }

    fn defer_state(&mut self, span: Span) -> Option<DeferState> {
        let signature = FunctionType {
            variadic: false,
            parameters: Vec::new(),
            returns: Vec::new(),
        };
        let thunk = self.types.function(signature.clone(), span);
        let symbol = self.closure_symbol("defer-node", span)?;
        let node = self.types.reserve_defined(symbol, span);
        let pointer = self.types.pointer(node, span);
        let record = self.capture_record(vec![pointer, thunk], span);
        self.types
            .define(node, TypeKind::Defined { underlying: record });

        let head_id = self.add_local(
            "\u{1}defer.head".into(),
            pointer,
            hir::LocalKind::User,
            span,
        )?;
        let head = local(head_id, pointer, span);
        let nil = hir::Expr {
            kind: hir::ExprKind::Nil,
            ty: pointer,
            span,
        };
        self.source_values.push(declare(head_id, nil.clone(), span));
        let pending = hir::Expr {
            kind: hir::ExprKind::Binary {
                op: ast::BinaryOp::Ne,
                lhs: Box::new(head.clone()),
                rhs: Box::new(nil),
            },
            ty: TypeId::BOOL,
            span,
        };
        let current = deref(head.clone(), node, span);
        let call_id =
            self.add_local("\u{1}defer.call".into(), thunk, hir::LocalKind::User, span)?;
        let epilogue = hir::Block {
            statements: vec![hir::Stmt::For {
                condition: Some(pending),
                body: hir::Block {
                    statements: vec![
                        declare(call_id, field(current.clone(), 1, thunk, span), span),
                        assign(head.clone(), field(current, 0, pointer, span), span),
                        hir::Stmt::Call(hir::Call {
                            callee: Box::new(local(call_id, thunk, span)),
                            signature,
                            arguments: Vec::new(),
                            span,
                        }),
                    ],
                    span,
                },
                post: hir::Block {
                    statements: Vec::new(),
                    span,
                },
                span,
            }],
            span,
        };
        Some(DeferState {
            head,
            node,
            thunk,
            epilogue,
        })
    }
}

fn assign(target: hir::Expr, value: hir::Expr, span: Span) -> hir::Stmt {
    hir::Stmt::Assign {
        targets: vec![Some(target)],
        values: hir::ValueList::Expressions(vec![value]),
        op: None,
        overloaded: None,
        span,
    }
}
