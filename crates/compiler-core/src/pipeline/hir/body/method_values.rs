//! Bind a selected receiver into a function value.
use super::{
    BodyLowerer,
    closures::{deref, environment_parameter, environment_record, field, local},
    composition::{Member, Selection},
};
use crate::{
    ir::{ast, hir},
    semantic::{FunctionType, TypeKind},
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn lower_member_value(
        &mut self,
        base: hir::Expr,
        member: &ast::Ident,
        span: Span,
    ) -> Option<hir::Expr> {
        let name = &member.name;
        let key = self.selector_key(name);
        if matches!(
            self.types.underlying_kind(base.ty),
            Some(TypeKind::Interface(_))
        ) {
            let (callee, signature) = self.interface_method(base.clone(), key, span)?;
            return self.bind_method(base, callee, signature, member.span, span);
        }

        let addressable = self.addressable(&base) && !self.is_raw_place(&base);
        let mut selection = self.select_method_member(base.ty, &key, false, true, span);
        // Taking the base's address implicitly can make a pointer method
        // visible to a direct call, but cannot displace a value field selector.
        if addressable && !matches!(selection.0, Selection::Found(_, Member::Field)) {
            selection = self.select_method_member(base.ty, &key, true, true, span);
        }
        let (selected, dereference) = selection;
        let (path, member_kind) = match selected {
            Selection::Found(path, member_kind) => (path, member_kind),
            Selection::Ambiguous => {
                return self.fail(span, format!("ambiguous promoted member `{name}`"));
            }
            Selection::Missing => {
                if self.private_method_exists(base.ty, &key, addressable, span) {
                    return self.fail(span, format!("method `{name}` is not exported"));
                }
                return self.lower_field(base, name, span);
            }
        };
        let receiver = if !path.is_empty() && dereference {
            let Some(TypeKind::Pointer(pointee)) = self.types.underlying_kind(base.ty) else {
                return None;
            };
            deref(base, *pointee, span)
        } else {
            base
        };
        let receiver = Self::embedded_path(receiver, &path, span);
        let Member::Method(candidate) = member_kind else {
            return Some(receiver);
        };
        let signature = candidate.signature.function_type();
        let expected = signature.parameters[0];
        if receiver.ty != expected {
            let actual = self.types.display(receiver.ty).to_string();
            let expected = self.types.display(expected).to_string();
            return self.fail(
                span,
                format!(
                    "method value `{name}` requires receiver type `{expected}`, found `{actual}`"
                ),
            );
        }
        self.reference(member.span, candidate.declaration);
        let callee = hir::Expr {
            kind: hir::ExprKind::Function(candidate.symbol),
            ty: self.types.function(signature.clone(), span),
            span,
        };
        self.bind_method(receiver, callee, signature, member.span, span)
    }

    fn bind_method(
        &mut self,
        receiver: hir::Expr,
        mut callee: hir::Expr,
        signature: FunctionType,
        member_span: Span,
        span: Span,
    ) -> Option<hir::Expr> {
        let receiver = self.finish_value(receiver)?;
        let symbol = self.closure_symbol("method-value", member_span)?;
        let mut bound = signature.clone();
        if matches!(callee.kind, hir::ExprKind::Function(_)) {
            bound.parameters.remove(0);
        }
        let ty = self.types.function(bound.clone(), span);
        self.record_generation_type(receiver.ty);
        self.record_generation_type(ty);
        let environment = self.capture_record(vec![receiver.ty], span);
        let record = environment_record(hir::LocalId(0), environment, self.types, span);
        let snapshot = field(record, 0, receiver.ty, span);
        let parameters = std::iter::once(environment_parameter(span))
            .chain(
                bound
                    .parameters
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| hir::Parameter {
                        name: format!("arg{index}"),
                        ty: *ty,
                        span,
                    }),
            )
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
        let mut arguments = Vec::with_capacity(signature.parameters.len());
        match &mut callee.kind {
            hir::ExprKind::InterfaceMethod { receiver, .. } => **receiver = snapshot,
            _ => arguments.push(snapshot),
        }
        arguments.extend(
            locals[1..]
                .iter()
                .map(|parameter| local(parameter.id, parameter.ty, span)),
        );
        let call = hir::Call {
            callee: Box::new(callee),
            arguments,
            signature,
            span,
        };
        let statement = if bound.returns.is_empty() {
            hir::Stmt::Call(call)
        } else {
            hir::Stmt::Return {
                values: hir::ValueList::Call(call),
                span,
            }
        };
        self.add_generated_function(
            symbol.clone(),
            hir::Signature {
                parameters,
                returns: bound.returns,
                variadic: bound.variadic,
                span,
            },
            hir::TypedBody {
                locals,
                block: hir::Block {
                    statements: vec![statement],
                    span,
                },
                epilogue: None,
                named_results: Default::default(),
            },
            span,
        );
        Some(self.closure(symbol, ty, Some(environment), vec![receiver], span))
    }
}
