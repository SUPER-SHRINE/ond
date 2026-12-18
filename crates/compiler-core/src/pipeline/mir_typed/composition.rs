//! Preserve the callee snapshot and lower dispatch adapters through the ordinary call ABI.
use super::FunctionBuilder;
use crate::{ir::hir, mir, semantic::MethodKey, source::Span};

impl FunctionBuilder<'_> {
    pub(super) fn lower_interface_callee(
        &mut self,
        call: &hir::Call,
        receiver: &hir::Expr,
        key: &MethodKey,
        receiver_type: mir::TypeId,
    ) -> Option<(mir::Callee, mir::FunctionType, Vec<mir::ValueId>)> {
        let receiver = self.lower_expr(receiver)?;
        let mut arguments = Vec::with_capacity(call.arguments.len() + 1);
        arguments.push(self.emit_value(
            receiver_type,
            mir::InstructionKind::InterfaceReceiver { value: receiver },
            call.span,
        ));
        for argument in &call.arguments {
            arguments.push(self.lower_expr(argument)?);
        }
        let callee = self.emit_value(
            call.callee.ty,
            mir::InstructionKind::InterfaceLookup {
                value: receiver,
                key: key.clone(),
            },
            call.span,
        );
        let mut signature = call.signature.clone();
        signature.parameters.insert(0, receiver_type);
        Some((mir::Callee::Indirect(callee), signature, arguments))
    }

    pub(super) fn lower_interface_pack(
        &mut self,
        source: &hir::Expr,
        pointer_type: mir::TypeId,
        methods: &[hir::InterfaceBinding],
    ) -> Option<mir::InstructionKind> {
        let value = self.lower_expr(source)?;
        let table = format!(
            "{}:{}.{}",
            self.function_name.len(),
            self.function_name,
            self.next_instruction
        );
        let mir::TypeKind::Pointer(pointee) = self.types.underlying_kind(pointer_type)? else {
            return None;
        };
        let mut keys = Vec::with_capacity(methods.len());
        for (index, method) in methods.iter().enumerate() {
            let name = format!("{}{table}.{index}", mir::INTERFACE_ADAPTER_PREFIX);
            self.adapters
                .push(adapter(name, pointer_type, *pointee, method));
            keys.push(method.key.clone());
        }
        Some(mir::InstructionKind::InterfacePack {
            value,
            table,
            by_reference: source.ty == pointer_type,
            keys,
        })
    }
}

fn adapter(
    name: String,
    pointer: mir::TypeId,
    pointee: mir::TypeId,
    method: &hir::InterfaceBinding,
) -> hir::FuncItem {
    let span = Span::synthetic();
    let signature = hir::Signature {
        parameters: [mir::TypeId::U32, pointer]
            .into_iter()
            .chain(method.signature.parameters[1..].iter().copied())
            .enumerate()
            .map(|(index, ty)| hir::Parameter {
                name: format!("arg{index}"),
                ty,
                span,
            })
            .collect(),
        returns: method.signature.returns.clone(),
        variadic: method.signature.variadic,
        span,
    };
    let locals = signature
        .parameters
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
    let mut arguments = locals
        .iter()
        .skip(1)
        .map(|local| hir::Expr {
            kind: hir::ExprKind::Local(local.id),
            ty: local.ty,
            span,
        })
        .collect::<Vec<_>>();
    let receiver_type = method.signature.parameters[0];
    if pointer != receiver_type || !method.path.is_empty() {
        let mut receiver = hir::Expr {
            kind: hir::ExprKind::Dereference(Box::new(arguments[0].clone())),
            ty: pointee,
            span,
        };
        for &(index, ty) in &method.path {
            receiver = hir::Expr {
                kind: hir::ExprKind::Field {
                    base: Box::new(receiver),
                    index,
                },
                ty,
                span,
            };
        }
        if receiver.ty != receiver_type {
            receiver = hir::Expr {
                kind: hir::ExprKind::AddressOf(Box::new(receiver)),
                ty: receiver_type,
                span,
            };
        }
        arguments[0] = receiver;
    }
    let call = hir::Call {
        callee: Box::new(hir::Expr {
            kind: hir::ExprKind::Function(method.symbol.clone()),
            ty: method.function_type,
            span,
        }),
        signature: method.signature.clone(),
        arguments,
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
    hir::FuncItem {
        canonical_name: name.clone(),
        name,
        receiver: None,
        signature,
        span,
        body: hir::Body::Typed(hir::TypedBody {
            locals,
            epilogue: None,
            named_results: Default::default(),
            block: hir::Block {
                statements: vec![statement],
                span,
            },
        }),
    }
}
