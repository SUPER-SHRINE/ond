use super::{
    BodyLowerer,
    closures::{declare, local},
};
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};

struct Iteration {
    condition: Option<hir::Expr>,
    prefix: Vec<hir::Stmt>,
    post: Vec<hir::Stmt>,
    items: [hir::Expr; 2],
}

impl BodyLowerer<'_> {
    pub(super) fn lower_iteration(
        &mut self,
        stmt: &ast::ForStmt,
        bindings: &[ast::Ident],
        source: &ast::Expr,
        returns: &[TypeId],
    ) -> Option<hir::Stmt> {
        if !(1..=2).contains(&bindings.len()) {
            return self.fail(stmt.span, "iteration requires one or two bindings");
        }
        let source = self.lower_expr(source, None)?;
        let span = stmt.span;
        let mut setup = Vec::new();
        let Iteration {
            condition,
            mut prefix,
            post,
            items,
        } = match self.types.underlying_kind(source.ty).cloned() {
            Some(TypeKind::Map { key, value }) => {
                let map_type = source.ty;
                let source = self.finish_value(source)?;
                let map = self.iteration_slot(source, &mut setup, span)?;
                let bucket = self.iteration_slot(integer(0, span), &mut setup, span)?;
                let previous = self.iteration_slot(
                    hir::Expr {
                        kind: hir::ExprKind::Nil,
                        ty: map_type,
                        span,
                    },
                    &mut setup,
                    span,
                )?;
                let key_slot = self.iteration_local(key)?;
                let value_slot = self.iteration_local(value)?;
                let present = self.iteration_local(TypeId::BOOL)?;
                let step = hir::Stmt::LocalDecl {
                    locals: vec![
                        Some(bucket),
                        Some(previous),
                        Some(key_slot),
                        Some(value_slot),
                        Some(present),
                    ],
                    values: hir::ValueList::MapNext {
                        map: local(map, map_type, span),
                        bucket: local(bucket, TypeId::U32, span),
                        previous: local(previous, map_type, span),
                        key_type: key,
                        value_type: value,
                    },
                    span,
                };
                let stop = hir::Stmt::If {
                    condition: hir::Expr {
                        kind: hir::ExprKind::Unary {
                            op: ast::UnaryOp::Not,
                            operand: Box::new(local(present, TypeId::BOOL, span)),
                        },
                        ty: TypeId::BOOL,
                        span,
                    },
                    then_block: block(vec![hir::Stmt::Break(span)], span),
                    else_block: block(Vec::new(), span),
                    span,
                };
                Iteration {
                    condition: None,
                    prefix: vec![step, stop],
                    post: Vec::new(),
                    items: [local(key_slot, key, span), local(value_slot, value, span)],
                }
            }
            Some(TypeKind::Array { length, .. }) => {
                let base = if self.addressable(&source) {
                    let pointer = self.types.pointer(source.ty, span);
                    let address = hir::Expr {
                        kind: hir::ExprKind::AddressOf(Box::new(source)),
                        ty: pointer,
                        span,
                    };
                    let slot = self.iteration_slot(address, &mut setup, span)?;
                    local(slot, pointer, span)
                } else {
                    let ty = source.ty;
                    let value = self.finish_value(source)?;
                    let slot = self.iteration_slot(value, &mut setup, span)?;
                    local(slot, ty, span)
                };
                self.index_iteration(base, integer(length, span), &mut setup, span)?
            }
            Some(TypeKind::Slice(_)) => {
                let ty = source.ty;
                let source = self.finish_value(source)?;
                let slot = self.iteration_slot(source, &mut setup, span)?;
                let base = local(slot, ty, span);
                let limit = hir::Expr {
                    kind: hir::ExprKind::SliceMeasure {
                        slice: Box::new(base.clone()),
                        capacity: false,
                    },
                    ty: TypeId::U32,
                    span,
                };
                self.index_iteration(base, limit, &mut setup, span)?
            }
            _ => return self.fail(source.span, "iteration requires an array, slice, or map"),
        };
        let names = self.names.clone();
        let constants = self.constants.clone();
        let poisoned_names = self.poisoned_names.clone();
        let scope = std::mem::take(&mut self.scope_names);
        let mut locals = Vec::new();
        let mut values = Vec::new();
        for (binding, value) in bindings.iter().zip(items) {
            if binding.name != "_" {
                let id = self.add_local(
                    binding.name.clone(),
                    value.ty,
                    hir::LocalKind::User,
                    binding.span,
                )?;
                self.declare_local(&binding.name, "local variable", binding.span);
                locals.push(Some(id));
                values.push(value);
            }
        }
        prefix.push(hir::Stmt::LocalDecl {
            locals,
            values: hir::ValueList::Expressions(values),
            span,
        });
        self.loop_depth += 1;
        let body = self.lower_block(&stmt.body, returns)?;
        self.loop_depth -= 1;
        prefix.extend(body.statements);
        self.names = names;
        self.constants = constants;
        self.poisoned_names = poisoned_names;
        self.scope_names = scope;
        setup.push(hir::Stmt::For {
            condition,
            body: block(prefix, stmt.body.span),
            post: block(post, span),
            span,
        });
        Some(hir::Stmt::Block(block(setup, span)))
    }

    fn index_iteration(
        &mut self,
        base: hir::Expr,
        limit: hir::Expr,
        setup: &mut Vec<hir::Stmt>,
        span: Span,
    ) -> Option<Iteration> {
        let slot = self.iteration_slot(integer(0, span), setup, span)?;
        let index = local(slot, TypeId::U32, span);
        let condition = binary(ast::BinaryOp::Lt, index.clone(), limit, TypeId::BOOL, span);
        let item = self.builtin_index(base, index.clone(), span)?;
        let post = hir::Stmt::Assign {
            targets: vec![Some(index.clone())],
            values: hir::ValueList::Expressions(vec![integer(1, span)]),
            op: Some(ast::BinaryOp::Add),
            overloaded: None,
            span,
        };
        Some(Iteration {
            condition: Some(condition),
            prefix: Vec::new(),
            post: vec![post],
            items: [item, index],
        })
    }

    fn iteration_slot(
        &mut self,
        value: hir::Expr,
        setup: &mut Vec<hir::Stmt>,
        span: Span,
    ) -> Option<hir::LocalId> {
        let id = self.iteration_local(value.ty)?;
        setup.push(declare(id, value, span));
        Some(id)
    }

    fn iteration_local(&mut self, ty: TypeId) -> Option<hir::LocalId> {
        self.add_local("_".to_owned(), ty, hir::LocalKind::User, Span::synthetic())
    }
}

fn block(statements: Vec<hir::Stmt>, span: Span) -> hir::Block {
    hir::Block { statements, span }
}

fn integer(n: u32, span: Span) -> hir::Expr {
    hir::Expr {
        kind: hir::ExprKind::Integer(n.into()),
        ty: TypeId::U32,
        span,
    }
}

fn binary(op: ast::BinaryOp, lhs: hir::Expr, rhs: hir::Expr, ty: TypeId, span: Span) -> hir::Expr {
    hir::Expr {
        kind: hir::ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        ty,
        span,
    }
}
