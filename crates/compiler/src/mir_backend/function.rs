//! Two-word and scalar lowering with short-lived result registers and stack backing.
use super::{emit::Emitter, frame::Frame, memory, *};
use ond_protocol::debug::{DebugOperation, ReturnAddressLocation};

pub(super) struct PendingFunctionDebug {
    pub frame_size: u32,
    pub return_address_offset: u32,
    pub unwind: Vec<PendingUnwindRow>,
    pub ranges: Vec<PendingDebugRange>,
}

pub(super) struct PendingUnwindRow {
    pub offset: u32,
    pub cfa_sp_offset: u32,
    pub return_address: ReturnAddressLocation,
}

pub(super) struct PendingDebugRange {
    pub start: u32,
    pub end: u32,
    pub operation: DebugOperation,
    pub message: Option<String>,
    pub span: Span,
}

enum LoweringVariant {
    Standard,
    #[cfg(test)]
    NoForwarding,
    #[cfg(test)]
    NoLoops,
    #[cfg(test)]
    NoReturnRelay,
    #[cfg(test)]
    KeepDiscardedCallResults,
    #[cfg(test)]
    NoMapIterationReuse,
}

impl LoweringVariant {
    fn forward(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::NoForwarding => false,
            _ => true,
        }
    }

    fn looped(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::NoLoops => false,
            _ => true,
        }
    }

    fn emit_return_relay(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::NoReturnRelay => false,
            _ => true,
        }
    }

    fn omit_discarded_call_results(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::KeepDiscardedCallResults => false,
            _ => true,
        }
    }

    fn reuse_map_iteration_value(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::NoMapIterationReuse => false,
            _ => true,
        }
    }
}

pub(super) fn lower(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(p, f, e, &quotient_reuse::plan(f), LoweringVariant::Standard)
}

#[cfg(test)]
pub(super) fn lower_without_quotient_reuse(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(
        p,
        f,
        e,
        &quotient_reuse::Plan::new(),
        LoweringVariant::Standard,
    )
}

#[cfg(test)]
pub(super) fn lower_without_map_iteration_reuse(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(
        p,
        f,
        e,
        &quotient_reuse::plan(f),
        LoweringVariant::NoMapIterationReuse,
    )
}

#[cfg(test)]
pub(super) fn lower_without_private_array_copies(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(
        p,
        f,
        e,
        &quotient_reuse::plan(f),
        LoweringVariant::NoForwarding,
    )
}

#[cfg(test)]
pub(super) fn lower_without_private_copy_loops(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(p, f, e, &quotient_reuse::plan(f), LoweringVariant::NoLoops)
}

#[cfg(test)]
pub(super) fn lower_without_return_relay(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(
        p,
        f,
        e,
        &quotient_reuse::plan(f),
        LoweringVariant::NoReturnRelay,
    )
}

#[cfg(test)]
pub(super) fn lower_with_discarded_call_results(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
) -> Result<PendingFunctionDebug, Diagnostic> {
    lower_body_using(
        p,
        f,
        e,
        &quotient_reuse::plan(f),
        LoweringVariant::KeepDiscardedCallResults,
    )
}

fn lower_body_using(
    p: &mir::Project,
    f: &mir::Function,
    e: &mut Emitter,
    quotients: &quotient_reuse::Plan,
    variant: LoweringVariant,
) -> Result<PendingFunctionDebug, Diagnostic> {
    let signature = mir::FunctionType {
        variadic: false,
        parameters: f
            .parameters
            .iter()
            .map(|id| f.locals[id.0 as usize].ty)
            .collect(),
        returns: f.returns.clone(),
    };
    let abi = layout::abi(&p.types, &signature, f.span)?;
    let mut aggregates = super::local_aggregate::LocalAggregates::new(&p.types, f, &abi);
    // Keep the existing small-aggregate optimization and its original frame.
    let private_copies = if variant.forward() && aggregates.is_none() {
        private_array_copy::Plan::new(p, f, &abi)
    } else {
        private_array_copy::Plan::default()
    };
    let package_initializer = p.packages.iter().any(|package| {
        package
            .initializer
            .as_ref()
            .is_some_and(|initializer| initializer.name == f.name)
    });
    let frame = Frame::new(
        f,
        &p.types,
        &abi,
        &private_copies,
        &e.noescape,
        package_initializer,
    )?;
    let gc_roots = gc::Liveness::new(&p.types, f, &frame)?;
    let function_start = e.offset(f.span)?;
    let mut unwind = vec![PendingUnwindRow {
        offset: 0,
        cfa_sp_offset: 0,
        return_address: ReturnAddressLocation::LinkRegister,
    }];
    let mut ranges = Vec::new();
    // Preserve all register parameters until captured, including hidden return pointer.
    let overflow_start = e.offset(f.span)?;
    e.immediate(12, frame.size);
    e.emit(13, 13, 14, 12, 2);
    e.trap_if_nonzero(13);
    e.emit(1, 12, 12, 12, 0);
    e.emit(0, 12, 12, 0, 1);
    e.emit(0, 12, 14, 12, 0);
    e.symbol(13, "__ond_stack_bottom", f.span)?;
    e.emit(13, 13, 12, 13, 2);
    e.trap_if_nonzero(13);
    let overflow_end = e.offset(f.span)?;
    ranges.push(PendingDebugRange {
        start: overflow_start - function_start,
        end: overflow_end - function_start,
        operation: DebugOperation::StackOverflow,
        message: None,
        span: f.span,
    });
    e.emit(0, 14, 12, 0, 0);
    unwind.push(PendingUnwindRow {
        offset: e.offset(f.span)? - function_start,
        cfa_sp_offset: frame.size,
        return_address: ReturnAddressLocation::LinkRegister,
    });
    e.store(15, frame.ra);
    unwind.push(PendingUnwindRow {
        offset: e.offset(f.span)? - function_start,
        cfa_sp_offset: frame.size,
        return_address: ReturnAddressLocation::StackOffset(frame.ra),
    });
    // Control-flow merges can make a root slot live before its first write.
    for offset in &gc_roots.local_slots {
        e.store(0, *offset);
    }
    if let Some(head) = frame.temporary_head {
        e.store(0, head);
    }
    let capture = |e: &mut Emitter, arg: layout::Argument| match arg {
        layout::Argument::Register(r) => r,
        layout::Argument::Stack(o) => {
            e.load(12, frame.size + o);
            12
        }
    };
    let aggregate_parameters = f
        .parameters
        .iter()
        .any(|id| layout::aggregate(&p.types, f.locals[id.0 as usize].ty));
    let hidden = usize::from(abi.hidden.is_some());
    if aggregate_parameters {
        for (n, arg) in abi.hidden.iter().chain(&abi.arguments).enumerate() {
            let reg = capture(e, *arg);
            e.store(reg, frame.incoming[n]);
        }
    } else if let Some(arg) = abi.hidden {
        let reg = capture(e, arg);
        e.store(reg, frame.incoming[0]);
    }
    let mut incoming = hidden;
    for id in &f.parameters {
        let ty = f.locals[id.0 as usize].ty;
        let input = frame.incoming[incoming];
        if layout::aggregate(&p.types, ty) {
            e.load(4, input);
            memory::address(e, 5, frame.local(*id));
            memory::copy(e, &p.types, ty, f.span)?;
        } else {
            let scalar = layout::scalar(&p.types, ty, f.span)?;
            for word in 0..layout::words(&p.types, ty) {
                let index = incoming + word as usize;
                let reg = if aggregate_parameters {
                    e.load(1, frame.incoming[index]);
                    1
                } else {
                    capture(e, abi.arguments[index - hidden])
                };
                if word == 0 {
                    ops::normalize(e, reg, scalar);
                }
                e.store(reg, frame.local(*id) + 4 * word);
            }
        }
        incoming += layout::words(&p.types, ty) as usize;
    }
    let labels: Vec<_> = f.blocks.iter().map(|_| e.label()).collect();
    e.branch(0, labels[f.entry.0 as usize], f.span);
    let private_copy_loops = variant.looped()
        && f.locals.iter().any(|l| {
            matches!(
                p.types.underlying_kind(l.ty),
                Some(mir::TypeKind::Array { .. })
            )
        })
        && private_array_copy::private_places(p, f, &abi);
    // The test baseline emits the original transfers for the same candidate
    // and records matching operation/source information for those transfers.
    let return_relay = return_relay::Plan::new(p, f, &abi);
    let discarded_call_results = discarded_call_results::Plan::new(p, f, &abi);
    let fixed_constants = fixed::Constants::new(&p.types, f);
    let direct_adapters = composition::direct_adapters(f);
    let mut cx = Context {
        p,
        f,
        e,
        frame,
        gc_roots,
        labels,
        abi,
        function_start,
        unwind: &mut unwind,
        ranges: &mut ranges,
        retained: None,
        previous: None,
        private_copy_loops,
        return_relay: return_relay.as_ref(),
        emit_return_relay: variant.emit_return_relay(),
        discarded_call_results: discarded_call_results.as_ref(),
        omit_discarded_call_results: variant.omit_discarded_call_results(),
        fixed_constants,
        direct_adapters: &direct_adapters,
    };
    let proven_bounds = super::bounds::proven_checks(&p.types, f);
    let map_iteration = if variant.reuse_map_iteration_value() {
        map_iteration_reuse::plan(&p.types, f)
    } else {
        map_iteration_reuse::Plan::new()
    };
    for b in &f.blocks {
        cx.e.bind(cx.labels[b.id.0 as usize]);
        cx.retained = None;
        let mut initializer_base = None;
        let in_place = super::slices::in_place_appends(&p.types, f, b);
        for i in &b.instructions {
            if proven_bounds.contains(&i.id) {
                continue;
            }
            if let mir::InstructionKind::Constant(_) = i.kind
                && cx.frame.initializer.inlined(i.results[0])
            {
                continue;
            }
            cx.previous = cx.retained.take();
            if private_copies.eliminated_instructions.contains(&i.id) {
                continue;
            }
            let start = cx.e.offset(i.span)?;
            if let Some(store) = cx.frame.initializer.stores.get(&i.id) {
                let mir::InstructionKind::Store { place, .. } = &i.kind else {
                    unreachable!("planned initializer store");
                };
                store.emit(
                    &p.types,
                    &cx.frame,
                    cx.e,
                    place,
                    &mut initializer_base,
                    i.span,
                )?;
            } else {
                initializer_base = None;
                if let Some(&value) = private_copies.copies.get(&i.id) {
                    let mir::InstructionKind::AggregateCopy { destination, .. } = &i.kind else {
                        unreachable!("planned aggregate copy");
                    };
                    // The ValueId already captures the RHS. Keep the destination
                    // access and source range at the original copy.
                    cx.store(destination, value, i.span)?;
                } else if let Some(&value) = map_iteration.get(&i.id) {
                    cx.reuse_iterated_map_value(i, value);
                } else if !aggregates.as_mut().is_some_and(|a| a.emit(&mut cx, i)) {
                    cx.instruction(i, quotients.get(&i.id).copied(), in_place.contains(&i.id))?;
                }
            }
            let end = cx.e.offset(i.span)?;
            let operation = instruction_operation(i, cx.e.has_call_since(start), f, &p.types);
            let aggregate_transfer = match &i.kind {
                mir::InstructionKind::Load { place, .. }
                | mir::InstructionKind::Store { place, .. } => {
                    layout::copy_by_leaves(&p.types, place.ty)
                }
                mir::InstructionKind::AggregateCopy { .. } => true,
                mir::InstructionKind::SliceAppend { .. } => in_place.contains(&i.id),
                _ => false,
            };
            if aggregate_transfer {
                cx.record_aggregate_accesses(start, end, operation, i.span);
            }
            if !matches!(i.kind, mir::InstructionKind::InlineAssembly { .. }) {
                cx.record_range(start, end, operation, None, i.span);
            }
        }
        let start = cx.e.offset(b.terminator.span)?;
        cx.terminator(&b.terminator)?;
        let end = cx.e.offset(b.terminator.span)?;
        let (operation, message) = terminator_operation(&b.terminator);
        cx.record_range(start, end, operation, message, b.terminator.span);
    }
    if f.blocks.iter().flat_map(|b| &b.instructions).any(|i| {
        matches!(
            i.kind,
            mir::InstructionKind::InlineAssembly { noreturn: true, .. }
        )
    }) {
        cx.unwind.clear();
    }
    Ok(PendingFunctionDebug {
        frame_size: cx.frame.size,
        return_address_offset: cx.frame.ra,
        unwind,
        ranges,
    })
}
pub(super) struct Context<'a> {
    pub p: &'a mir::Project,
    pub f: &'a mir::Function,
    pub e: &'a mut Emitter,
    pub frame: Frame,
    pub gc_roots: gc::Liveness,
    pub labels: Vec<usize>,
    pub abi: layout::AbiPlan,
    pub function_start: u32,
    pub unwind: &'a mut Vec<PendingUnwindRow>,
    pub ranges: &'a mut Vec<PendingDebugRange>,
    pub(super) retained: Option<mir::ValueId>,
    previous: Option<mir::ValueId>,
    private_copy_loops: bool,
    pub(super) return_relay: Option<&'a return_relay::Plan>,
    pub(super) emit_return_relay: bool,
    pub(super) discarded_call_results: Option<&'a discarded_call_results::Plan>,
    pub(super) omit_discarded_call_results: bool,
    pub(super) fixed_constants: fixed::Constants,
    pub(super) direct_adapters: &'a std::collections::BTreeMap<mir::ValueId, String>,
}
impl Context<'_> {
    pub(super) fn record_aggregate_accesses(
        &mut self,
        start: u32,
        end: u32,
        enclosing: DebugOperation,
        span: Span,
    ) {
        // Emit overrides first so a single-instruction transfer also wins the width tie.
        self.ranges.extend(
            self.e
                .aggregate_accesses(start, end)
                .filter(|(_, operation)| *operation != enclosing)
                .map(|(pc, operation)| PendingDebugRange {
                    start: pc - self.function_start,
                    end: pc - self.function_start + 4,
                    operation,
                    message: None,
                    span,
                }),
        );
    }
    pub(super) fn record_range(
        &mut self,
        start: u32,
        end: u32,
        operation: DebugOperation,
        message: Option<String>,
        span: Span,
    ) {
        if start < end {
            self.ranges.push(PendingDebugRange {
                start: start - self.function_start,
                end: end - self.function_start,
                operation,
                message,
                span,
            });
        }
    }
    pub(super) fn load(&mut self, id: mir::ValueId, reg: u8) {
        self.load_word(id, 0, reg);
    }
    /// Only call before an instruction has written its operand registers.
    pub(super) fn load_first(&mut self, id: mir::ValueId, words: u32) {
        if self.previous.take() != Some(id) {
            self.load(id, 1);
            if words == 2 {
                self.load_word(id, 1, 2);
            }
        }
    }
    pub(super) fn load_word(&mut self, id: mir::ValueId, word: u32, reg: u8) {
        self.e.load(reg, self.frame.value(id) + 4 * word);
    }
    pub(super) fn store_result(&mut self, id: mir::ValueId, reg: u8) {
        for word in 0..layout::words(&self.p.types, self.ty(id)) {
            self.e
                .store(reg + word as u8, self.frame.value(id) + 4 * word);
        }
    }
    pub(super) fn ty(&self, id: mir::ValueId) -> mir::TypeId {
        self.f.values[id.0 as usize].ty
    }
    fn copy_aggregate(&mut self, ty: mir::TypeId, span: Span) -> Result<(), Diagnostic> {
        if self.private_copy_loops {
            memory::copy_private_array(self.e, &self.p.types, ty, span)
        } else {
            memory::copy(self.e, &self.p.types, ty, span)
        }
    }
    fn store(
        &mut self,
        place: &mir::Place,
        value: mir::ValueId,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.place(place, span)?;
        self.e.emit(0, 5, 4, 0, 0);
        if layout::copy_by_leaves(&self.p.types, place.ty) {
            memory::address(self.e, 4, self.frame.value(value));
            self.copy_aggregate(place.ty, span)?;
        } else {
            self.load(value, 1);
            if layout::words(&self.p.types, place.ty) == 2 {
                self.load_word(value, 1, 2);
            }
            memory::write(
                self.e,
                1,
                5,
                0,
                layout::scalar(&self.p.types, place.ty, span)?,
            );
        }
        Ok(())
    }
    fn instruction(
        &mut self,
        i: &mir::Instruction,
        quotient: Option<mir::ValueId>,
        append_in_place: bool,
    ) -> Result<(), Diagnostic> {
        use mir::InstructionKind as I;
        match &i.kind {
            I::Constant(c) => {
                if let mir::Constant::Zero(ty) | mir::Constant::Nil(ty) = c {
                    if layout::copy_by_leaves(&self.p.types, *ty) {
                        memory::address(self.e, 5, self.frame.value(i.results[0]));
                        for (offset, s) in layout::leaves(&self.p.types, *ty, i.span)? {
                            memory::write(self.e, 0, 5, offset, s);
                        }
                        return Ok(());
                    }
                }
                match c {
                    mir::Constant::Zero(_) | mir::Constant::Nil(_) => {
                        self.e.immediate(1, 0);
                        if layout::words(&self.p.types, c.ty()) == 2 {
                            self.e.immediate(2, 0);
                        }
                    }
                    mir::Constant::Integer { bits, .. }
                    | mir::Constant::NumericBits { bits, .. } => {
                        self.e.immediate(1, *bits as u32);
                        if layout::words(&self.p.types, c.ty()) == 2 {
                            self.e.immediate(2, (*bits >> 32) as u32);
                        }
                    }
                    mir::Constant::Float32 { bits, .. } => self.e.immediate(1, *bits),
                    mir::Constant::Bool { value, .. } => self.e.immediate(1, u32::from(*value)),
                    mir::Constant::StringBytes { bytes, .. } => {
                        return self.string_literal(i, bytes);
                    }
                    mir::Constant::Function { symbol, .. } => {
                        self.e.symbol(1, symbol, i.span)?;
                        self.e.immediate(2, 0);
                    }
                }
            }
            I::PackClosure {
                symbol,
                environment,
            } => {
                self.e.symbol(1, symbol, i.span)?;
                self.load(*environment, 2);
            }
            I::CaptureEnvironment { base } => {
                self.load(*base, 1);
                self.e.immediate(2, 0);
            }
            I::Here { path, line } => return self.here(i, *path, *line),
            I::StringConcat { lhs, rhs } => return self.string_concat(i, *lhs, *rhs),
            I::StringConvert { value } => return self.string_convert(i, *value),
            I::StringIndex { base, index } => self.string_index(i, *base, *index)?,
            I::StringEqual { lhs, rhs } => self.string_equal(i, *lhs, *rhs),
            I::BufferAlloc { size } => self.buffer_alloc(i, *size)?,
            I::BufferFree { handle } => return self.buffer_free(*handle, i.span),
            I::BufferLen { handle } => self.buffer_len(*handle, i.span)?,
            I::BufferRaw { handle } => self.buffer_raw(*handle, i.span)?,
            I::MapMake { .. } => return self.map_make(i),
            I::MapLen { map } => self.map_len(i, *map),
            I::MapNext {
                map,
                bucket,
                previous,
            } => return self.map_next(i, *map, *bucket, *previous),
            I::MapLookup { map, key } => return self.map_lookup(i, *map, *key),
            I::MapWrite { map, key, value } => return self.map_write(i, *map, *key, *value),
            I::SliceMake { length, capacity } => return self.slice_make(i, *length, *capacity),
            I::SliceAppend {
                slice,
                values,
                spread,
            } => return self.slice_append(i, *slice, values, *spread, append_in_place),
            I::SliceRange { slice, lo, hi } => return self.slice_range(i, *slice, *lo, *hi),
            I::SliceMeasure { slice, capacity } => {
                self.load_word(*slice, if *capacity { 3 } else { 2 }, 1)
            }
            I::InterfacePack {
                value,
                by_reference,
                table,
                ..
            } => {
                return self.interface_pack(i, *value, *by_reference, table);
            }
            I::InterfaceNarrow { value } => {
                return self.copy_slots(
                    self.frame.value(*value),
                    self.frame.value(i.results[0]),
                    self.ty(i.results[0]),
                    i.span,
                );
            }
            I::InterfaceReceiver { value } => {
                self.load_word(*value, 0, 1);
                self.load_word(*value, 1, 2);
            }
            I::InterfaceLookup { value, key } => {
                let result = i.results[0];
                if self.direct_adapters.contains_key(&result) {
                    // Liveness still describes the indirect callee's environment root.
                    self.e.store(0, self.frame.value(result) + 4);
                    return Ok(());
                }
                self.interface_lookup(i, *value, key)?;
            }
            I::AddressOf(p) => {
                self.reference(p, i.span)?;
            }
            I::LocalStorageLive(local) => {
                if self.frame.promoted.contains(local) {
                    self.allocate_local(i, *local)?;
                }
            }
            I::Load { place, .. } => {
                self.place(place, i.span)?;
                if layout::copy_by_leaves(&self.p.types, place.ty) {
                    memory::address(self.e, 5, self.frame.value(i.results[0]));
                    return if matches!(place.base, mir::PlaceBase::Local(_)) {
                        self.copy_aggregate(place.ty, i.span)
                    } else {
                        memory::copy(self.e, &self.p.types, place.ty, i.span)
                    };
                }
                memory::read(
                    self.e,
                    1,
                    4,
                    0,
                    layout::scalar(&self.p.types, place.ty, i.span)?,
                );
            }
            I::Store { place, value, .. } => {
                self.store(place, *value, i.span)?;
            }
            I::AggregateCopy {
                destination,
                source,
                ..
            } => {
                self.place(source, i.span)?;
                memory::address(self.e, 5, self.frame.scratch);
                self.copy_aggregate(source.ty, i.span)?;
                self.place(destination, i.span)?;
                self.e.emit(0, 5, 4, 0, 0);
                memory::address(self.e, 4, self.frame.scratch);
                self.copy_aggregate(source.ty, i.span)?;
            }
            I::InlineAssembly {
                program,
                noreturn,
                inputs,
                outputs,
            } => {
                return self.inline_asm(i, program, *noreturn, inputs, outputs);
            }
            I::Check(check) => self.numeric_check(check, i.span)?,
            I::Unary { op, operand } => {
                let ty = self.ty(*operand);
                self.load_first(*operand, layout::words(&self.p.types, ty));
                if *op == mir::UnaryOp::FloatPlus {
                    self.float_positive(ty, i.span);
                } else if *op == mir::UnaryOp::FixedNegate {
                    fixed::negate_loaded(self.e, self.p.types.fixed_fraction(ty).unwrap(), i.span);
                } else if self.p.types.underlying_id(ty) == Some(mir::TypeId::F64) {
                    self.e.call(&runtime::Helper::Neg64.symbol(), i.span)?;
                } else if self.float(ty) {
                    self.e.call(&runtime::Helper::F32Neg.symbol(), i.span)?;
                } else if layout::words(&self.p.types, ty) == 2 {
                    match op {
                        mir::UnaryOp::Negate => wide::negate(self.e),
                        mir::UnaryOp::BitNot => {
                            self.e.emit(1, 1, 1, 1, 0);
                            self.e.emit(1, 2, 2, 2, 0);
                        }
                        _ => unreachable!(),
                    }
                } else {
                    ops::unary(self.e, *op);
                }
            }
            I::Binary {
                op,
                lhs,
                rhs,
                overflow,
            } => {
                if let Some(quotient) = quotient {
                    self.remainder_from_quotient(*lhs, *rhs, quotient);
                } else {
                    self.numeric_binary(*op, *lhs, *rhs, *overflow, i.span)?;
                }
            }
            I::Cast {
                value,
                to,
                behavior,
            } => {
                if layout::copy_by_leaves(&self.p.types, *to) {
                    return self.copy_slots(
                        self.frame.value(*value),
                        self.frame.value(i.results[0]),
                        *to,
                        i.span,
                    );
                }
                self.numeric_cast(*value, *to, *behavior, i.span)?;
            }
            I::Call {
                callee,
                signature,
                arguments,
                ..
            } => return self.call(i, callee, signature, arguments),
        }
        if let Some(result) = i.results.first() {
            ops::normalize(
                self.e,
                1,
                layout::scalar(&self.p.types, self.ty(*result), i.span)?,
            );
            self.store_result(*result, 1);
            self.retained = Some(*result);
        }
        Ok(())
    }
    fn edge(&mut self, edge: &mir::Edge, span: Span) -> Result<(), Diagnostic> {
        let params = self.f.blocks[edge.target.0 as usize].parameters.clone();
        for (src, dst) in edge.arguments.iter().zip(&params) {
            self.copy_slots(
                self.frame.value(*src),
                self.frame.edges[dst.0 as usize],
                self.ty(*src),
                span,
            )?;
        }
        for dst in params {
            self.copy_slots(
                self.frame.edges[dst.0 as usize],
                self.frame.value(dst),
                self.ty(dst),
                span,
            )?;
        }
        self.e.branch(0, self.labels[edge.target.0 as usize], span);
        Ok(())
    }
    fn terminator(&mut self, t: &mir::Terminator) -> Result<(), Diagnostic> {
        match &t.kind {
            mir::TerminatorKind::Jump(edge) => self.edge(edge, t.span)?,
            mir::TerminatorKind::Branch {
                condition,
                then_edge,
                else_edge,
            } => {
                let otherwise = self.e.label();
                self.load(*condition, 1);
                self.e.branch(1, otherwise, t.span);
                self.edge(then_edge, t.span)?;
                self.e.bind(otherwise);
                self.edge(else_edge, t.span)?;
            }
            mir::TerminatorKind::Return(values) => {
                self.return_values(values, t.span)?;
                self.release_temporary_backing(t.span);
                self.e.load(15, self.frame.ra);
                self.unwind.push(PendingUnwindRow {
                    offset: self.e.offset(t.span)? - self.function_start,
                    cfa_sp_offset: self.frame.size,
                    return_address: ReturnAddressLocation::LinkRegister,
                });
                self.e.release_frame(self.frame.size);
                self.unwind.push(PendingUnwindRow {
                    offset: self.e.offset(t.span)? - self.function_start,
                    cfa_sp_offset: 0,
                    return_address: ReturnAddressLocation::LinkRegister,
                });
                self.e.emit(12, 0, 0, 15, 0);
                self.unwind.push(PendingUnwindRow {
                    offset: self.e.offset(t.span)? - self.function_start,
                    cfa_sp_offset: self.frame.size,
                    return_address: ReturnAddressLocation::StackOffset(self.frame.ra),
                });
            }
            mir::TerminatorKind::Trap(_) | mir::TerminatorKind::Unreachable => self.e.trap(),
        }
        Ok(())
    }
}

fn instruction_operation(
    instruction: &mir::Instruction,
    emitted_call: bool,
    function: &mir::Function,
    types: &mir::TypeTable,
) -> DebugOperation {
    match &instruction.kind {
        mir::InstructionKind::Load { .. } => DebugOperation::MemoryRead,
        mir::InstructionKind::Store { .. } | mir::InstructionKind::AggregateCopy { .. } => {
            DebugOperation::MemoryWrite
        }
        mir::InstructionKind::Call { .. } => DebugOperation::Call,
        mir::InstructionKind::Check(mir::Check::Bounds { .. } | mir::Check::SliceBounds { .. })
        | mir::InstructionKind::SliceRange { .. } => DebugOperation::BoundsCheck,
        mir::InstructionKind::Check(mir::Check::NonZero { .. }) => DebugOperation::DivisionByZero,
        mir::InstructionKind::Check(mir::Check::SignedDivisionOverflow { .. }) => {
            DebugOperation::SignedDivisionOverflow
        }
        mir::InstructionKind::Unary {
            op: mir::UnaryOp::FixedNegate,
            ..
        } if !emitted_call => DebugOperation::FixedPointOverflow,
        mir::InstructionKind::Binary { op, lhs, .. }
            if !emitted_call
                && matches!(
                    op,
                    mir::BinaryOp::Add | mir::BinaryOp::Subtract | mir::BinaryOp::Multiply
                )
                && types
                    .fixed_fraction(function.values[lhs.0 as usize].ty)
                    .is_some() =>
        {
            DebugOperation::FixedPointOverflow
        }
        mir::InstructionKind::Cast {
            behavior: mir::CastBehavior::Checked,
            ..
        } => DebugOperation::InvalidConversion,
        _ if emitted_call => DebugOperation::Call,
        _ => DebugOperation::Source,
    }
}

fn terminator_operation(terminator: &mir::Terminator) -> (DebugOperation, Option<String>) {
    match &terminator.kind {
        mir::TerminatorKind::Trap(mir::TrapKind::Explicit(message)) => {
            (DebugOperation::ExplicitTrap, Some(message.clone()))
        }
        mir::TerminatorKind::Trap(mir::TrapKind::Bounds) => (DebugOperation::BoundsCheck, None),
        mir::TerminatorKind::Trap(mir::TrapKind::DivisionByZero) => {
            (DebugOperation::DivisionByZero, None)
        }
        mir::TerminatorKind::Trap(mir::TrapKind::SignedDivisionOverflow) => {
            (DebugOperation::SignedDivisionOverflow, None)
        }
        mir::TerminatorKind::Trap(mir::TrapKind::FixedPointOverflow) => {
            (DebugOperation::FixedPointOverflow, None)
        }
        mir::TerminatorKind::Trap(mir::TrapKind::InvalidConversion) => {
            (DebugOperation::InvalidConversion, None)
        }
        mir::TerminatorKind::Trap(mir::TrapKind::StackOverflow) => {
            (DebugOperation::StackOverflow, None)
        }
        _ => (DebugOperation::Source, None),
    }
}
