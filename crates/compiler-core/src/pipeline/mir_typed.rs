//! Typed HIR to MIR CFG construction.
mod closures;
mod composition;
mod inline_asm;
mod memory;
mod switch;
use crate::{
    FrontendError,
    ir::{ast, hir},
    mir,
    source::Span,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn lower_to_mir(
    hir: &hir::Project,
    elide_narrow_roundtrips: bool,
) -> Result<mir::Project, FrontendError> {
    let mut packages = Vec::new();
    for package in &hir.packages {
        let mut functions = Vec::new();
        let mut adapters = Vec::new();
        for item in &package.items {
            if let hir::Item::Func(function) = item {
                functions.push(lower_function(
                    &hir.types,
                    function,
                    elide_narrow_roundtrips,
                    &mut adapters,
                )?);
            }
        }
        for function in &package.generated_functions {
            functions.push(lower_function(
                &hir.types,
                function,
                elide_narrow_roundtrips,
                &mut adapters,
            )?);
        }
        let initializer = package
            .initializer
            .as_ref()
            .map(|function| {
                lower_function(&hir.types, function, elide_narrow_roundtrips, &mut adapters)
            })
            .transpose()?;
        for adapter in adapters {
            functions.push(lower_function(
                &hir.types,
                &adapter,
                elide_narrow_roundtrips,
                &mut Vec::new(),
            )?);
        }
        packages.push(mir::Package {
            id: package.id,
            imports: package.imports.clone(),
            logical_path: package.logical_path.clone(),
            functions,
            globals: package
                .items
                .iter()
                .filter_map(|item| match item {
                    hir::Item::Var(item) => Some(&item.globals),
                    _ => None,
                })
                .flatten()
                .flatten()
                .map(|global| {
                    Ok(mir::Global {
                        symbol: global.symbol.clone(),
                        ty: global.ty,
                        initializer: global
                            .initializer
                            .as_ref()
                            .map(|value| lower_static_value(&hir.types, value))
                            .transpose()?,
                        span: global.span,
                    })
                })
                .collect::<Result<Vec<_>, FrontendError>>()?,
            statics: package
                .statics
                .iter()
                .map(|item| {
                    Ok(mir::Static {
                        symbol: item.symbol.clone(),
                        value: lower_static_value(&hir.types, &item.value)?,
                        exported: item.exported,
                        span: item.span,
                    })
                })
                .collect::<Result<Vec<_>, FrontendError>>()?,
            initializer,
        });
    }
    Ok(mir::Project {
        types: hir.types.clone(),
        packages,
        initialization_order: hir.initialization_order.clone(),
    })
}

fn lower_static_value(
    types: &crate::semantic::TypeTable,
    expr: &hir::Expr,
) -> Result<mir::StaticValue, FrontendError> {
    let kind = match &expr.kind {
        hir::ExprKind::Zero => mir::StaticValueKind::Zero,
        hir::ExprKind::Integer(value) => mir::StaticValueKind::Integer(*value),
        hir::ExprKind::Float32(value) => mir::StaticValueKind::Float32(*value),
        hir::ExprKind::Float64(value) | hir::ExprKind::Fixed(value) => {
            mir::StaticValueKind::NumericBits(*value)
        }
        hir::ExprKind::Bool(value) => mir::StaticValueKind::Bool(*value),
        hir::ExprKind::Nil => mir::StaticValueKind::Nil,
        hir::ExprKind::StringBytes(bytes) => mir::StaticValueKind::StringBytes(bytes.clone()),
        hir::ExprKind::Function(symbol) => {
            let Some(crate::semantic::TypeKind::Function(signature)) =
                types.underlying_kind(expr.ty)
            else {
                return Err(FrontendError::new(vec![crate::Diagnostic::error(
                    expr.span,
                    "static function value has non-function type",
                )]));
            };
            mir::StaticValueKind::Function {
                symbol: symbol.clone(),
                signature: signature.clone(),
            }
        }
        hir::ExprKind::Composite(values) => mir::StaticValueKind::Composite(
            values
                .iter()
                .map(|(index, value)| Ok((*index, lower_static_value(types, value)?)))
                .collect::<Result<Vec<_>, FrontendError>>()?,
        ),
        _ => {
            return Err(FrontendError::new(vec![crate::Diagnostic::error(
                expr.span,
                "static initializer was not fully evaluated",
            )]));
        }
    };
    Ok(mir::StaticValue { ty: expr.ty, kind })
}

fn lower_function(
    types: &crate::semantic::TypeTable,
    function: &hir::FuncItem,
    elide_narrow_roundtrips: bool,
    adapters: &mut Vec<hir::FuncItem>,
) -> Result<mir::Function, FrontendError> {
    let (locals, parameters) = match &function.body {
        hir::Body::Typed(body) => {
            let locals = body
                .locals
                .iter()
                .map(|local| mir::Local {
                    id: mir::LocalId(local.id.0),
                    name: Some(local.name.clone()),
                    ty: local.ty,
                    kind: match local.kind {
                        hir::LocalKind::Parameter => mir::LocalKind::Parameter,
                        hir::LocalKind::User => mir::LocalKind::User,
                    },
                    address_taken: false,
                    span: local.span,
                })
                .collect::<Vec<_>>();
            let parameters = body
                .locals
                .iter()
                .filter(|local| local.kind == hir::LocalKind::Parameter)
                .map(|local| mir::LocalId(local.id.0))
                .collect();
            (locals, parameters)
        }
    };

    let hir::Body::Typed(body) = &function.body;

    let mut builder = FunctionBuilder {
        types,
        function_name: &function.canonical_name,
        adapters,
        locals,
        values: Vec::new(),
        blocks: Vec::new(),
        current: None,
        next_instruction: 0,
        loops: Vec::new(),
        return_block: None,
        named_results: &body.named_results,
        direct_float_casts: elide_narrow_roundtrips.then(BTreeSet::new),
    };
    let entry = builder.new_block(function.span);
    builder.current = Some(entry);
    let mut return_values = Vec::new();
    if body.epilogue.is_some() || !body.named_results.is_empty() {
        let return_block = builder.new_block(function.span);
        builder.return_block = Some(return_block);
        for (index, ty) in function.signature.returns.iter().enumerate() {
            if body.named_results.contains_key(&index) {
                continue;
            }
            let value = mir::ValueId(builder.values.len() as u32);
            builder.values.push(mir::Value {
                id: value,
                ty: *ty,
                span: function.span,
            });
            builder.blocks[return_block.0 as usize]
                .parameters
                .push(value);
            return_values.push(value);
        }
    }
    {
        if builder.lower_block(&body.block).is_none() {
            return Err(FrontendError::new(vec![crate::Diagnostic::error(
                function.span,
                "internal MIR lowering failure for a typed HIR body",
            )]));
        }
        if function.signature.returns.is_empty() {
            builder.route_return(Vec::new(), function.span);
        }
    }
    if let Some(return_block) = builder.return_block {
        builder.current = Some(return_block);
        if let Some(epilogue) = &body.epilogue {
            builder.lower_block(epilogue).ok_or_else(|| {
                FrontendError::new(vec![crate::Diagnostic::error(
                    epilogue.span,
                    "internal MIR lowering failure for deferred calls",
                )])
            })?;
        }
        for (&index, id) in &body.named_results {
            let local = &builder.locals[id.0 as usize];
            let value = builder.load_place_value(
                mir::Place {
                    base: mir::PlaceBase::Local(mir::LocalId(id.0)),
                    projections: Vec::new(),
                    ty: local.ty,
                },
                local.span,
            );
            return_values.insert(index, value);
        }
        builder.terminate(mir::TerminatorKind::Return(return_values), function.span);
    }
    let mut lowered = mir::Function {
        name: function.canonical_name.clone(),
        parameters,
        returns: function.signature.returns.clone(),
        locals: builder.locals,
        values: builder.values,
        span: function.span,
        entry: mir::BlockId(0),
        blocks: builder.blocks,
    };
    for block in &mut lowered.blocks {
        block.instructions.retain(|instruction| {
            !matches!(instruction.kind, mir::InstructionKind::LocalStorageLive(id)
                if !lowered.locals[id.0 as usize].address_taken)
        });
    }
    prepare_address_taken_parameters(&mut lowered, builder.next_instruction);
    for (id, instruction) in lowered
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions)
        .enumerate()
    {
        instruction.id = mir::InstructionId(id as u32);
    }
    if let Some(direct_float_casts) = builder.direct_float_casts {
        mir::elide_narrow_f32_roundtrips(&mut lowered, &direct_float_casts);
    }
    Ok(lowered)
}

fn prepare_address_taken_parameters(function: &mut mir::Function, mut next_id: u32) {
    use mir::{AccessKind, Instruction, InstructionKind, LocalKind, Place, PlaceBase};
    let mut setup = Vec::new();
    for parameter in &mut function.parameters {
        let local = &mut function.locals[parameter.0 as usize];
        if !local.address_taken {
            continue;
        }
        local.kind = LocalKind::User;
        let (id, ty, span) = (local.id, local.ty, local.span);
        let incoming = mir::LocalId(function.locals.len() as u32);
        function.locals.push(mir::Local {
            id: incoming,
            name: None,
            ty,
            kind: LocalKind::Parameter,
            address_taken: false,
            span,
        });
        *parameter = incoming;
        let place = |id| Place {
            base: PlaceBase::Local(id),
            projections: vec![],
            ty,
        };
        let value = mir::ValueId(function.values.len() as u32);
        function.values.push(mir::Value {
            id: value,
            ty,
            span,
        });
        for (kind, results) in [
            (
                InstructionKind::Load {
                    place: place(incoming),
                    access: AccessKind::Local,
                },
                vec![value],
            ),
            (InstructionKind::LocalStorageLive(id), vec![]),
            (
                InstructionKind::Store {
                    place: place(id),
                    value,
                    access: AccessKind::Local,
                },
                vec![],
            ),
        ] {
            setup.push(Instruction {
                id: mir::InstructionId(next_id),
                results,
                kind,
                span,
            });
            next_id += 1;
        }
    }
    function.blocks[function.entry.0 as usize]
        .instructions
        .splice(..0, setup);
}

struct FunctionBuilder<'a> {
    types: &'a crate::semantic::TypeTable,
    function_name: &'a str,
    adapters: &'a mut Vec<hir::FuncItem>,
    locals: Vec<mir::Local>,
    values: Vec<mir::Value>,
    blocks: Vec<mir::BasicBlock>,
    current: Option<mir::BlockId>,
    next_instruction: u32,
    loops: Vec<(mir::BlockId, mir::BlockId)>,
    return_block: Option<mir::BlockId>,
    named_results: &'a BTreeMap<usize, hir::LocalId>,
    direct_float_casts: Option<BTreeSet<mir::ValueId>>,
}

impl FunctionBuilder<'_> {
    fn lower_block(&mut self, block: &hir::Block) -> Option<()> {
        for statement in &block.statements {
            if self.current.is_none() {
                break;
            }
            match statement {
                hir::Stmt::InlineAssembly {
                    noreturn,
                    inputs,
                    outputs,
                    program,
                    span,
                } => {
                    self.lower_asm(*noreturn, inputs, outputs, program, *span)?;
                }
                hir::Stmt::LocalDecl {
                    locals,
                    values,
                    span,
                } => {
                    let evaluated = self.lower_values(values)?;
                    if locals.len() != evaluated.len() {
                        return None;
                    }
                    for (local, value) in locals.iter().zip(evaluated) {
                        let Some(local) = local else {
                            continue;
                        };
                        let ty = self.locals[local.0 as usize].ty;
                        let place = mir::Place {
                            base: mir::PlaceBase::Local(mir::LocalId(local.0)),
                            projections: Vec::new(),
                            ty,
                        };
                        // A short declaration can reuse an existing result binding.
                        if !self.named_results.values().any(|id| id == local)
                            || self.locals[local.0 as usize].span == *span
                        {
                            self.emit_effect(
                                mir::InstructionKind::LocalStorageLive(mir::LocalId(local.0)),
                                *span,
                            );
                        }
                        self.store_value(place, value, *span);
                    }
                }
                hir::Stmt::Assign {
                    targets,
                    values,
                    op,
                    overloaded,
                    span,
                } => {
                    let targets = targets
                        .iter()
                        .map(|target| match target {
                            Some(target) => {
                                let mut checks = Vec::new();
                                let place = if op.is_none() {
                                    self.lower_place_with_checks(target, Some(&mut checks))?
                                } else {
                                    self.lower_place(target)?
                                };
                                Some(Some((place, checks)))
                            }
                            None => Some(None),
                        })
                        .collect::<Option<Vec<_>>>()?;
                    if let Some(op) = op {
                        let [Some((place, _))] = targets.as_slice() else {
                            return None;
                        };
                        let place = place.clone();
                        let lhs = self.load_place_value(place.clone(), *span);
                        let receiver = if let Some(call) = overloaded {
                            Some(self.resolved_receiver_value(
                                call.arguments.first()?,
                                lhs,
                                Some(&place),
                                *span,
                            )?)
                        } else {
                            None
                        };
                        let evaluated = self.lower_values(values)?;
                        let [rhs] = evaluated.as_slice() else {
                            return None;
                        };
                        if let Some(call) = overloaded {
                            let hir::ExprKind::Function(symbol) = &call.callee.kind else {
                                return None;
                            };
                            let [result_ty] = call.signature.returns.as_slice() else {
                                return None;
                            };
                            if *result_ty != place.ty {
                                return None;
                            }
                            let receiver = receiver?;
                            let result = mir::ValueId(self.values.len() as u32);
                            self.values.push(mir::Value {
                                id: result,
                                ty: *result_ty,
                                span: *span,
                            });
                            self.emit(
                                vec![result],
                                mir::InstructionKind::Call {
                                    callee: mir::Callee::Direct(symbol.clone()),
                                    signature: call.signature.clone(),
                                    arguments: vec![receiver, *rhs],
                                    effects: mir::CallEffects::Unknown,
                                },
                                *span,
                            );
                            self.store_value(place, result, *span);
                            continue;
                        }
                        if matches!(op, ast::BinaryOp::Div | ast::BinaryOp::Rem)
                            && (self.types.is_integer(place.ty)
                                || self.types.fixed_fraction(place.ty).is_some())
                        {
                            self.emit_effect(
                                mir::InstructionKind::Check(mir::Check::NonZero { value: *rhs }),
                                *span,
                            );
                            if *op == ast::BinaryOp::Div && self.types.is_signed_integer(place.ty) {
                                self.emit_effect(
                                    mir::InstructionKind::Check(
                                        mir::Check::SignedDivisionOverflow { lhs, rhs: *rhs },
                                    ),
                                    *span,
                                );
                            }
                        }
                        let result = self.emit_value(
                            place.ty,
                            self.compound_operation(*op, place.ty, lhs, *rhs)?,
                            *span,
                        );
                        self.store_value(place, result, *span);
                        continue;
                    }
                    let evaluated = self.lower_values(values)?;
                    if targets.len() != evaluated.len() {
                        return None;
                    }
                    for (place, value) in targets.into_iter().zip(evaluated) {
                        if let Some((place, checks)) = place {
                            for (check, check_span) in checks {
                                self.emit_effect(mir::InstructionKind::Check(check), check_span);
                            }
                            self.store_value(place, value, *span);
                        }
                    }
                }
                hir::Stmt::MapWrite {
                    map,
                    key,
                    value,
                    span,
                } => {
                    let map = self.lower_expr(map)?;
                    let key = self.lower_expr(key)?;
                    let value = match value {
                        Some(value) => Some(self.lower_expr(value)?),
                        None => None,
                    };
                    self.emit_effect(mir::InstructionKind::MapWrite { map, key, value }, *span);
                }
                hir::Stmt::IndexAssign(statement) => {
                    let hir::IndexAssignStmt {
                        base,
                        index,
                        getter,
                        values,
                        op,
                        overloaded,
                        setter,
                        span,
                    } = statement.as_ref();
                    let base_place = self.lower_place(base)?;
                    let base = self.load_place_value(base_place.clone(), base.span);
                    let getter_receiver = self.resolved_receiver_value(
                        getter.arguments.first()?,
                        base,
                        Some(&base_place),
                        *span,
                    )?;
                    let setter_receiver =
                        if getter.arguments.first()?.ty == setter.arguments.first()?.ty {
                            getter_receiver
                        } else {
                            self.resolved_receiver_value(
                                setter.arguments.first()?,
                                base,
                                Some(&base_place),
                                *span,
                            )?
                        };
                    let index = self.lower_expr(index)?;
                    let got =
                        self.emit_pre_evaluated_call(getter, vec![getter_receiver, index], *span)?;
                    let [lhs] = got.as_slice() else { return None };
                    let receiver = if let Some(call) = overloaded {
                        Some(self.resolved_receiver_value(
                            call.arguments.first()?,
                            *lhs,
                            None,
                            *span,
                        )?)
                    } else {
                        None
                    };
                    let rhs = self.lower_values(values)?;
                    let [rhs] = rhs.as_slice() else { return None };
                    let result = if let Some(call) = overloaded {
                        let receiver = receiver?;
                        let result =
                            self.emit_pre_evaluated_call(call, vec![receiver, *rhs], *span)?;
                        let [result] = result.as_slice() else {
                            return None;
                        };
                        *result
                    } else {
                        let ty = self.values[lhs.0 as usize].ty;
                        if matches!(op, ast::BinaryOp::Div | ast::BinaryOp::Rem)
                            && (self.types.is_integer(ty)
                                || self.types.fixed_fraction(ty).is_some())
                        {
                            self.emit_effect(
                                mir::InstructionKind::Check(mir::Check::NonZero { value: *rhs }),
                                *span,
                            );
                        }
                        self.emit_value(ty, self.compound_operation(*op, ty, *lhs, *rhs)?, *span)
                    };
                    self.emit_pre_evaluated_call(
                        setter,
                        vec![setter_receiver, index, result],
                        *span,
                    )?;
                }
                hir::Stmt::Expr(expr) => {
                    self.lower_expr(expr)?;
                }
                hir::Stmt::Call(call) => {
                    self.lower_call(call)?;
                }
                hir::Stmt::Trap { message, span } => {
                    self.terminate(
                        mir::TerminatorKind::Trap(mir::TrapKind::Explicit(message.clone())),
                        *span,
                    );
                }
                hir::Stmt::Return { values, span } => {
                    let values = match values {
                        hir::ValueList::Expressions(exprs) if !self.named_results.is_empty() => {
                            exprs
                                .iter()
                                .enumerate()
                                .filter(|(index, _)| !self.named_results.contains_key(index))
                                .map(|(_, expr)| self.lower_expr(expr))
                                .collect::<Option<Vec<_>>>()?
                        }
                        _ => self.lower_values(values)?,
                    };
                    self.route_return(values, *span);
                }
                hir::Stmt::Block(block) => {
                    self.lower_block(block)?;
                }
                hir::Stmt::If {
                    condition,
                    then_block,
                    else_block,
                    span,
                } => {
                    let value = self.lower_expr(condition)?;
                    let then_id = self.new_block(then_block.span);
                    let else_id = self.new_block(else_block.span);
                    let merge = self.new_block(*span);
                    self.terminate(
                        mir::TerminatorKind::Branch {
                            condition: value,
                            then_edge: edge(then_id),
                            else_edge: edge(else_id),
                        },
                        condition.span,
                    );
                    self.current = Some(then_id);
                    self.lower_block(then_block)?;
                    let then_falls = self.current.is_some();
                    self.jump(merge, *span);
                    self.current = Some(else_id);
                    self.lower_block(else_block)?;
                    let else_falls = self.current.is_some();
                    self.jump(merge, *span);
                    self.current = (then_falls || else_falls).then_some(merge);
                }
                hir::Stmt::For {
                    condition,
                    body,
                    post,
                    span,
                } => {
                    let header = self.new_block(*span);
                    let body_id = self.new_block(body.span);
                    let post_id = self.new_block(post.span);
                    let exit = self.new_block(*span);
                    self.jump(header, *span);
                    self.current = Some(header);
                    if let Some(condition) = condition {
                        let value = self.lower_expr(condition)?;
                        self.terminate(
                            mir::TerminatorKind::Branch {
                                condition: value,
                                then_edge: edge(body_id),
                                else_edge: edge(exit),
                            },
                            condition.span,
                        );
                    } else {
                        self.jump(body_id, *span);
                    }
                    self.loops.push((exit, post_id));
                    self.current = Some(body_id);
                    self.lower_block(body)?;
                    self.jump(post_id, *span);
                    self.loops.pop();
                    self.current = Some(post_id);
                    self.lower_block(post)?;
                    self.jump(header, *span);
                    self.current = Some(exit);
                }
                hir::Stmt::Break(span) => {
                    self.jump(self.loops.last()?.0, *span);
                }
                hir::Stmt::Continue(span) => {
                    self.jump(self.loops.last()?.1, *span);
                }
                hir::Stmt::Switch {
                    subject,
                    clauses,
                    span,
                } => {
                    self.lower_switch(subject, clauses, *span)?;
                }
            }
        }
        Some(())
    }

    fn compound_operation(
        &self,
        op: ast::BinaryOp,
        ty: mir::TypeId,
        lhs: mir::ValueId,
        rhs: mir::ValueId,
    ) -> Option<mir::InstructionKind> {
        if op == ast::BinaryOp::Add
            && matches!(self.types.underlying_kind(ty), Some(mir::TypeKind::String))
        {
            return Some(mir::InstructionKind::StringConcat { lhs, rhs });
        }
        Some(mir::InstructionKind::Binary {
            op: select_binary_op(self.types, op, ty)?,
            lhs,
            rhs,
            overflow: arithmetic_overflow(self.types, op, ty),
        })
    }

    fn lower_expr(&mut self, expr: &hir::Expr) -> Option<mir::ValueId> {
        let kind = match &expr.kind {
            hir::ExprKind::Index { base, index }
                if matches!(
                    self.types.underlying_kind(base.ty),
                    Some(mir::TypeKind::String)
                ) =>
            {
                mir::InstructionKind::StringIndex {
                    base: self.lower_expr(base)?,
                    index: self.lower_expr(index)?,
                }
            }
            hir::ExprKind::StringBytes(bytes) => {
                mir::InstructionKind::Constant(mir::Constant::StringBytes {
                    bytes: bytes.clone(),
                    ty: expr.ty,
                })
            }
            hir::ExprKind::Here { path, line } => {
                let path = self.emit_value(
                    mir::TypeId::STRING,
                    mir::InstructionKind::Constant(mir::Constant::StringBytes {
                        bytes: path.clone(),
                        ty: mir::TypeId::STRING,
                    }),
                    expr.span,
                );
                mir::InstructionKind::Here { path, line: *line }
            }
            hir::ExprKind::StringConvert(value) => mir::InstructionKind::StringConvert {
                value: self.lower_expr(value)?,
            },
            hir::ExprKind::Global(_)
            | hir::ExprKind::Dereference(_)
            | hir::ExprKind::AddressOf(_)
            | hir::ExprKind::Field { .. }
            | hir::ExprKind::Index { .. }
            | hir::ExprKind::Composite(_) => return self.lower_memory_expr(expr),
            hir::ExprKind::Call(call) => {
                return self.lower_call(call)?.into_iter().next();
            }
            hir::ExprKind::MapMake(hint) => {
                let hint = match hint {
                    Some(hint) => Some(self.lower_expr(hint)?),
                    None => None,
                };
                mir::InstructionKind::MapMake { hint }
            }
            hir::ExprKind::MapLookup { map, key } => mir::InstructionKind::MapLookup {
                map: self.lower_expr(map)?,
                key: self.lower_expr(key)?,
            },
            hir::ExprKind::MapLen(map) => mir::InstructionKind::MapLen {
                map: self.lower_expr(map)?,
            },
            hir::ExprKind::SliceMake { length, capacity } => {
                let length = self.lower_expr(length)?;
                let capacity = match capacity {
                    Some(capacity) => self.lower_expr(capacity)?,
                    None => length,
                };
                mir::InstructionKind::SliceMake { length, capacity }
            }
            hir::ExprKind::SliceAppend {
                slice,
                values,
                spread,
            } => {
                let slice = self.lower_expr(slice)?;
                let values = values
                    .iter()
                    .map(|v| self.lower_expr(v))
                    .collect::<Option<_>>()?;
                mir::InstructionKind::SliceAppend {
                    slice,
                    values,
                    spread: *spread,
                }
            }
            hir::ExprKind::SliceRange { base, lo, hi } => mir::InstructionKind::SliceRange {
                slice: self.lower_expr(base)?,
                lo: self.lower_expr(lo)?,
                hi: self.lower_expr(hi)?,
            },
            hir::ExprKind::SliceMeasure { slice, capacity } => mir::InstructionKind::SliceMeasure {
                slice: self.lower_expr(slice)?,
                capacity: *capacity,
            },
            hir::ExprKind::InterfacePack {
                value,
                pointer_type,
                methods,
            } => self.lower_interface_pack(value, *pointer_type, methods)?,
            hir::ExprKind::InterfaceNarrow(value) => mir::InstructionKind::InterfaceNarrow {
                value: self.lower_expr(value)?,
            },
            hir::ExprKind::InterfaceMethod { .. } => return None,
            hir::ExprKind::EvaluatedLength { value, length } => {
                self.lower_expr(value)?;
                mir::InstructionKind::Constant(mir::Constant::Integer {
                    bits: u64::from(*length),
                    ty: expr.ty,
                })
            }
            hir::ExprKind::Function(symbol) => {
                let mir::TypeKind::Function(signature) = self.types.underlying_kind(expr.ty)?
                else {
                    return None;
                };
                self.named_function_value(symbol, signature, expr.ty, expr.span)
            }
            hir::ExprKind::Closure {
                symbol,
                environment,
            } => match environment {
                Some(environment) => mir::InstructionKind::PackClosure {
                    symbol: symbol.clone(),
                    environment: self.lower_expr(environment)?,
                },
                None => {
                    let mir::TypeKind::Function(signature) = self.types.underlying_kind(expr.ty)?
                    else {
                        return None;
                    };
                    mir::InstructionKind::Constant(mir::Constant::Function {
                        symbol: symbol.clone(),
                        signature: signature.clone(),
                        ty: expr.ty,
                    })
                }
            },
            hir::ExprKind::CaptureEnvironment(base) => mir::InstructionKind::CaptureEnvironment {
                base: self.lower_expr(base)?,
            },
            hir::ExprKind::Zero => match self.types.underlying_kind(expr.ty)? {
                crate::semantic::TypeKind::Bool => {
                    mir::InstructionKind::Constant(mir::Constant::Bool {
                        value: false,
                        ty: expr.ty,
                    })
                }
                crate::semantic::TypeKind::F32 => {
                    mir::InstructionKind::Constant(mir::Constant::Float32 {
                        bits: 0,
                        ty: expr.ty,
                    })
                }
                crate::semantic::TypeKind::Pointer(_) | crate::semantic::TypeKind::Function(_) => {
                    mir::InstructionKind::Constant(mir::Constant::Nil(expr.ty))
                }
                kind if self.types.is_integer(expr.ty) => {
                    let _ = kind;
                    mir::InstructionKind::Constant(mir::Constant::Integer {
                        bits: 0,
                        ty: expr.ty,
                    })
                }
                _ => mir::InstructionKind::Constant(mir::Constant::Zero(expr.ty)),
            },
            hir::ExprKind::Integer(bits) => {
                mir::InstructionKind::Constant(mir::Constant::Integer {
                    bits: *bits,
                    ty: expr.ty,
                })
            }
            hir::ExprKind::Float64(bits) | hir::ExprKind::Fixed(bits) => {
                mir::InstructionKind::Constant(mir::Constant::NumericBits {
                    bits: *bits,
                    ty: expr.ty,
                })
            }
            hir::ExprKind::Float32(bits) => {
                mir::InstructionKind::Constant(mir::Constant::Float32 {
                    bits: *bits,
                    ty: expr.ty,
                })
            }
            hir::ExprKind::Bool(value) => mir::InstructionKind::Constant(mir::Constant::Bool {
                value: *value,
                ty: expr.ty,
            }),
            hir::ExprKind::Nil => mir::InstructionKind::Constant(mir::Constant::Nil(expr.ty)),
            hir::ExprKind::Local(local) => mir::InstructionKind::Load {
                place: mir::Place {
                    base: mir::PlaceBase::Local(mir::LocalId(local.0)),
                    projections: Vec::new(),
                    ty: expr.ty,
                },
                access: mir::AccessKind::Local,
            },
            hir::ExprKind::Unary { op, operand } => {
                let operand = self.lower_expr(operand)?;
                let op = match op {
                    ast::UnaryOp::Minus if self.types.fixed_fraction(expr.ty).is_some() => {
                        mir::UnaryOp::FixedNegate
                    }
                    ast::UnaryOp::Minus => mir::UnaryOp::Negate,
                    ast::UnaryOp::BitNot => mir::UnaryOp::BitNot,
                    ast::UnaryOp::Not => mir::UnaryOp::LogicalNot,
                    ast::UnaryOp::Plus if self.types.is_float(expr.ty) => mir::UnaryOp::FloatPlus,
                    ast::UnaryOp::Plus => return Some(operand),
                    _ => return None,
                };
                mir::InstructionKind::Unary { op, operand }
            }
            hir::ExprKind::Binary { op, lhs, rhs } => {
                if matches!(op, ast::BinaryOp::AndAnd | ast::BinaryOp::OrOr) {
                    let left = self.lower_expr(lhs)?;
                    let rhs_id = self.new_block(rhs.span);
                    let merge = self.new_block(expr.span);
                    let result = mir::ValueId(self.values.len() as u32);
                    self.values.push(mir::Value {
                        id: result,
                        ty: expr.ty,
                        span: expr.span,
                    });
                    self.blocks[merge.0 as usize].parameters.push(result);
                    let short_edge = mir::Edge {
                        target: merge,
                        arguments: vec![left],
                    };
                    let (then_edge, else_edge) = if *op == ast::BinaryOp::AndAnd {
                        (edge(rhs_id), short_edge)
                    } else {
                        (short_edge, edge(rhs_id))
                    };
                    self.terminate(
                        mir::TerminatorKind::Branch {
                            condition: left,
                            then_edge,
                            else_edge,
                        },
                        lhs.span,
                    );
                    self.current = Some(rhs_id);
                    let right = self.lower_expr(rhs)?;
                    self.terminate(
                        mir::TerminatorKind::Jump(mir::Edge {
                            target: merge,
                            arguments: vec![right],
                        }),
                        rhs.span,
                    );
                    self.current = Some(merge);
                    return Some(result);
                }
                let string = matches!(
                    self.types.underlying_kind(lhs.ty),
                    Some(mir::TypeKind::String)
                );
                let lhs = self.lower_expr(lhs)?;
                let rhs = self.lower_expr(rhs)?;
                if string {
                    let kind = match op {
                        ast::BinaryOp::Add => mir::InstructionKind::StringConcat { lhs, rhs },
                        ast::BinaryOp::Eq => mir::InstructionKind::StringEqual { lhs, rhs },
                        ast::BinaryOp::Ne => {
                            let operand = self.emit_value(
                                mir::TypeId::BOOL,
                                mir::InstructionKind::StringEqual { lhs, rhs },
                                expr.span,
                            );
                            mir::InstructionKind::Unary {
                                op: mir::UnaryOp::LogicalNot,
                                operand,
                            }
                        }
                        _ => return None,
                    };
                    return Some(self.emit_value(expr.ty, kind, expr.span));
                }
                if matches!(op, ast::BinaryOp::Div | ast::BinaryOp::Rem)
                    && (self.types.is_integer(lhs_type(self, lhs)?)
                        || self.types.fixed_fraction(lhs_type(self, lhs)?).is_some())
                {
                    self.emit_effect(
                        mir::InstructionKind::Check(mir::Check::NonZero { value: rhs }),
                        expr.span,
                    );
                    if *op == ast::BinaryOp::Div
                        && self.types.is_signed_integer(lhs_type(self, lhs)?)
                    {
                        self.emit_effect(
                            mir::InstructionKind::Check(mir::Check::SignedDivisionOverflow {
                                lhs,
                                rhs,
                            }),
                            expr.span,
                        );
                    }
                }
                mir::InstructionKind::Binary {
                    op: select_binary_op(self.types, *op, lhs_type(self, lhs)?)?,
                    lhs,
                    rhs,
                    overflow: arithmetic_overflow(self.types, *op, lhs_type(self, lhs)?),
                }
            }
            hir::ExprKind::Cast { value } => {
                // Unary plus may lower to its operand. Record directness before lowering.
                let direct_float_cast = value.ty == mir::TypeId::F32
                    && matches!(value.kind, hir::ExprKind::Cast { .. });
                let value = self.lower_expr(value)?;
                let from = lhs_type(self, value)?;
                let behavior = mir::cast_behavior(self.types, from, expr.ty);
                let result = self.emit_value(
                    expr.ty,
                    mir::InstructionKind::Cast {
                        value,
                        to: expr.ty,
                        behavior,
                    },
                    expr.span,
                );
                if direct_float_cast
                    && behavior == mir::CastBehavior::Checked
                    && let Some(casts) = &mut self.direct_float_casts
                {
                    casts.insert(result);
                }
                return Some(result);
            }
        };
        Some(self.emit_value(expr.ty, kind, expr.span))
    }

    fn lower_values(&mut self, values: &hir::ValueList) -> Option<Vec<mir::ValueId>> {
        match values {
            hir::ValueList::Expressions(values) => {
                values.iter().map(|value| self.lower_expr(value)).collect()
            }
            hir::ValueList::Call(call) => self.lower_call(call),
            hir::ValueList::MapLookup(expr) => {
                let hir::ExprKind::MapLookup { map, key } = &expr.kind else {
                    unreachable!("map lookup value list");
                };
                let map = self.lower_expr(map)?;
                let key = self.lower_expr(key)?;
                let results: Vec<_> = [expr.ty, mir::TypeId::BOOL]
                    .into_iter()
                    .map(|ty| {
                        let id = mir::ValueId(self.values.len() as u32);
                        self.values.push(mir::Value {
                            id,
                            ty,
                            span: expr.span,
                        });
                        id
                    })
                    .collect();
                self.emit(
                    results.clone(),
                    mir::InstructionKind::MapLookup { map, key },
                    expr.span,
                );
                Some(results)
            }
        }
    }

    fn lower_call(&mut self, call: &hir::Call) -> Option<Vec<mir::ValueId>> {
        // Evaluate the callee first, then arguments left to right. A direct
        // function reference has no evaluation effects of its own.
        let (callee, signature, arguments) = if let hir::ExprKind::InterfaceMethod {
            receiver,
            key,
            receiver_type,
        } = &call.callee.kind
        {
            self.lower_interface_callee(call, receiver, key, *receiver_type)?
        } else {
            let callee = match &call.callee.kind {
                hir::ExprKind::Function(symbol) => mir::Callee::Direct(symbol.clone()),
                _ => mir::Callee::Indirect(self.lower_expr(&call.callee)?),
            };
            let arguments = call
                .arguments
                .iter()
                .map(|arg| self.lower_expr(arg))
                .collect::<Option<Vec<_>>>()?;
            (callee, call.signature.clone(), arguments)
        };
        let results = call
            .signature
            .returns
            .iter()
            .map(|ty| {
                let id = mir::ValueId(self.values.len() as u32);
                self.values.push(mir::Value {
                    id,
                    ty: *ty,
                    span: call.span,
                });
                id
            })
            .collect::<Vec<_>>();
        self.emit(
            results.clone(),
            mir::InstructionKind::Call {
                callee,
                signature,
                arguments,
                effects: mir::CallEffects::Unknown,
            },
            call.span,
        );
        Some(results)
    }

    fn emit_pre_evaluated_call(
        &mut self,
        call: &hir::Call,
        arguments: Vec<mir::ValueId>,
        span: Span,
    ) -> Option<Vec<mir::ValueId>> {
        let hir::ExprKind::Function(symbol) = &call.callee.kind else {
            return None;
        };
        let results = call
            .signature
            .returns
            .iter()
            .map(|ty| {
                let id = mir::ValueId(self.values.len() as u32);
                self.values.push(mir::Value { id, ty: *ty, span });
                id
            })
            .collect::<Vec<_>>();
        self.emit(
            results.clone(),
            mir::InstructionKind::Call {
                callee: mir::Callee::Direct(symbol.clone()),
                signature: call.signature.clone(),
                arguments,
                effects: mir::CallEffects::Unknown,
            },
            span,
        );
        Some(results)
    }

    fn resolved_receiver_value(
        &mut self,
        receiver: &hir::Expr,
        value: mir::ValueId,
        place: Option<&mir::Place>,
        span: Span,
    ) -> Option<mir::ValueId> {
        if self.values.get(value.0 as usize)?.ty == receiver.ty {
            return Some(value);
        }
        match &receiver.kind {
            hir::ExprKind::AddressOf(_) => {
                let place = place?.clone();
                if let mir::PlaceBase::Local(id) = place.base {
                    self.locals[id.0 as usize].address_taken = true;
                }
                Some(self.emit_value(receiver.ty, mir::InstructionKind::AddressOf(place), span))
            }
            hir::ExprKind::Dereference(_) => Some(self.load_place_value(
                mir::Place {
                    base: mir::PlaceBase::Pointer(value),
                    projections: Vec::new(),
                    ty: receiver.ty,
                },
                span,
            )),
            _ => Some(value),
        }
    }

    fn emit_value(
        &mut self,
        ty: mir::TypeId,
        kind: mir::InstructionKind,
        span: Span,
    ) -> mir::ValueId {
        let value = mir::ValueId(self.values.len() as u32);
        self.values.push(mir::Value {
            id: value,
            ty,
            span,
        });
        self.emit(vec![value], kind, span);
        value
    }

    fn emit_effect(&mut self, kind: mir::InstructionKind, span: Span) {
        self.emit(Vec::new(), kind, span);
    }

    fn emit(&mut self, results: Vec<mir::ValueId>, kind: mir::InstructionKind, span: Span) {
        let id = mir::InstructionId(self.next_instruction);
        self.next_instruction += 1;
        self.blocks[self.current.expect("instruction requires an open block").0 as usize]
            .instructions
            .push(mir::Instruction {
                id,
                results,
                kind,
                span,
            });
    }

    fn new_block(&mut self, span: Span) -> mir::BlockId {
        let id = mir::BlockId(self.blocks.len() as u32);
        self.blocks.push(mir::BasicBlock {
            id,
            parameters: Vec::new(),
            instructions: Vec::new(),
            terminator: mir::Terminator {
                kind: mir::TerminatorKind::Unreachable,
                span,
            },
        });
        id
    }

    fn terminate(&mut self, kind: mir::TerminatorKind, span: Span) {
        if let Some(block) = self.current.take() {
            self.blocks[block.0 as usize].terminator = mir::Terminator { kind, span };
        }
    }

    fn jump(&mut self, target: mir::BlockId, span: Span) {
        self.terminate(mir::TerminatorKind::Jump(edge(target)), span);
    }

    fn route_return(&mut self, values: Vec<mir::ValueId>, span: Span) {
        if let Some(target) = self.return_block {
            self.terminate(
                mir::TerminatorKind::Jump(mir::Edge {
                    target,
                    arguments: values,
                }),
                span,
            );
        } else {
            self.terminate(mir::TerminatorKind::Return(values), span);
        }
    }
}

fn edge(target: mir::BlockId) -> mir::Edge {
    mir::Edge {
        target,
        arguments: Vec::new(),
    }
}

fn lhs_type(builder: &FunctionBuilder<'_>, value: mir::ValueId) -> Option<mir::TypeId> {
    builder.values.get(value.0 as usize).map(|value| value.ty)
}

fn arithmetic_overflow(
    types: &crate::semantic::TypeTable,
    op: ast::BinaryOp,
    ty: mir::TypeId,
) -> mir::OverflowBehavior {
    use ast::BinaryOp::*;
    if (matches!(op, Div | Rem) && types.is_integer(ty))
        || (matches!(op, Add | Sub | Mul | Div | Rem) && types.fixed_fraction(ty).is_some())
    {
        mir::OverflowBehavior::Checked
    } else {
        mir::OverflowBehavior::Wrap
    }
}

fn select_binary_op(
    types: &crate::semantic::TypeTable,
    op: ast::BinaryOp,
    ty: mir::TypeId,
) -> Option<mir::BinaryOp> {
    use ast::BinaryOp as Ast;
    use mir::BinaryOp as Mir;

    let signed = types.is_signed_integer(ty) || types.fixed_fraction(ty).is_some();
    let float = types.is_float(ty);
    Some(match op {
        Ast::Add if float => Mir::FloatAdd,
        Ast::Sub if float => Mir::FloatSubtract,
        Ast::Mul if float => Mir::FloatMultiply,
        Ast::Div if float => Mir::FloatDivide,
        Ast::Add => Mir::Add,
        Ast::Sub => Mir::Subtract,
        Ast::Mul => Mir::Multiply,
        Ast::Div => Mir::Divide,
        Ast::Rem => Mir::Remainder,
        Ast::BitAnd => Mir::BitAnd,
        Ast::BitOr => Mir::BitOr,
        Ast::BitXor => Mir::BitXor,
        Ast::BitAndNot => Mir::BitAndNot,
        Ast::ShiftLeft => Mir::ShiftLeft,
        Ast::ShiftRight if signed => Mir::ShiftRightArithmetic,
        Ast::ShiftRight => Mir::ShiftRightLogical,
        Ast::Eq if float => Mir::FloatEqual,
        Ast::Ne if float => Mir::FloatNotEqual,
        Ast::Lt if float => Mir::FloatLess,
        Ast::Le if float => Mir::FloatLessEqual,
        Ast::Gt if float => Mir::FloatGreater,
        Ast::Ge if float => Mir::FloatGreaterEqual,
        Ast::Eq => Mir::Equal,
        Ast::Ne => Mir::NotEqual,
        Ast::Lt if signed => Mir::LessSigned,
        Ast::Lt => Mir::LessUnsigned,
        Ast::Le if signed => Mir::LessEqualSigned,
        Ast::Le => Mir::LessEqualUnsigned,
        Ast::Gt if signed => Mir::GreaterSigned,
        Ast::Gt => Mir::GreaterUnsigned,
        Ast::Ge if signed => Mir::GreaterEqualSigned,
        Ast::Ge => Mir::GreaterEqualUnsigned,
        Ast::AndAnd | Ast::OrOr => return None,
    })
}
