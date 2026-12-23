//! ABI marshaling. Argument copies, snapshots and return areas never overlap.
use super::{function::Context, memory, *};
use ond_protocol::debug::DebugOperation;
impl Context<'_> {
    pub(super) fn call(
        &mut self,
        i: &mir::Instruction,
        callee: &mir::Callee,
        signature: &mir::FunctionType,
        arguments: &[mir::ValueId],
    ) -> Result<(), Diagnostic> {
        let abi = layout::call_abi(&self.p.types, callee, signature, i.span)?;
        let copies = self.frame.calls[&i.id].arguments.clone();
        let returns = self.frame.calls[&i.id].returns;
        for (value, copy) in arguments.iter().zip(&copies) {
            if let Some(slot) = copy {
                self.copy_slots(self.frame.value(*value), *slot, self.ty(*value), i.span)?;
            }
        }
        // Copying clobbers r1..r5; populate argument registers only afterwards.
        if let Some(location) = abi.hidden {
            self.argument_address(location, returns);
        }
        let target = match callee {
            mir::Callee::Direct(name) => Some(name.as_str()),
            mir::Callee::Indirect(value) => self.direct_adapters.get(value).map(String::as_str),
        };
        let mut locations = abi.arguments.into_iter();
        if let mir::Callee::Indirect(value) = callee {
            if target.is_none() {
                self.load(*value, 12);
                self.e.emit(13, 12, 12, 0, 0);
                let start = self.e.offset(i.span)?;
                self.e.trap_if_nonzero(12);
                let end = self.e.offset(i.span)?;
                self.record_range(
                    start,
                    end,
                    DebugOperation::ExplicitTrap,
                    Some("nil function call".into()),
                    i.span,
                );
            }
            let Some(layout::Argument::Register(register)) = locations.next() else {
                unreachable!("the first ordinary ABI word is in a register");
            };
            if target.is_some() {
                self.e.immediate(register, 0);
            } else {
                self.load_word(*value, 1, register);
            }
        }
        for (value, copy) in arguments.iter().zip(copies) {
            if let Some(slot) = copy {
                self.argument_address(locations.next().unwrap(), slot);
            } else {
                for word in 0..layout::words(&self.p.types, self.ty(*value)) {
                    match locations.next().unwrap() {
                        layout::Argument::Register(r) => self.load_word(*value, word, r),
                        layout::Argument::Stack(o) => {
                            self.load_word(*value, word, 12);
                            self.e.store(12, o);
                        }
                    }
                }
            }
        }
        if let mir::Callee::Indirect(value) = callee
            && target.is_none()
        {
            self.load(*value, 12);
        }
        self.record_user_safepoint(i)?;
        if let Some(name) = target {
            self.e.call(name, i.span)?;
        } else {
            self.e.emit(12, 15, 0, 12, 0);
        }
        if abi.hidden.is_some() {
            let relay = self.return_relay.filter(|relay| relay.call == i.id);
            let discarded = self
                .discarded_call_results
                .filter(|plan| plan.calls.contains(&i.id));
            // Start after the call slot, which the linker can rewrite.
            let start = (relay.is_some() || discarded.is_some())
                .then(|| self.e.offset(i.span))
                .transpose()?;
            if let Some(relay) = relay.filter(|_| self.emit_return_relay) {
                relay.read_child(self.e, returns);
            } else {
                for (value, offset) in i.results.iter().zip(abi.return_offsets) {
                    if layout::copy_by_leaves(&self.p.types, self.ty(*value)) {
                        self.copy_slots(
                            returns + offset,
                            self.frame.value(*value),
                            self.ty(*value),
                            i.span,
                        )?;
                    } else {
                        memory::address(self.e, 4, returns + offset);
                        memory::read(
                            self.e,
                            1,
                            4,
                            0,
                            layout::scalar(&self.p.types, self.ty(*value), i.span)?,
                        );
                        if !self.omit_discarded_call_results
                            || discarded.is_none_or(|plan| plan.used[value.0 as usize])
                        {
                            self.store_result(*value, 1);
                        }
                    }
                }
            }
            if let Some(start) = start {
                let end = self.e.offset(i.span)?;
                self.record_aggregate_accesses(start, end, DebugOperation::Call, i.span);
            }
        } else {
            let mut r = 1;
            for value in &i.results {
                ops::normalize(
                    self.e,
                    r,
                    layout::scalar(&self.p.types, self.ty(*value), i.span)?,
                );
                self.store_result(*value, r);
                r += layout::words(&self.p.types, self.ty(*value)) as u8;
            }
        }
        if abi.hidden.is_none()
            && let [result] = i.results.as_slice()
        {
            self.retained = Some(*result);
        }
        Ok(())
    }
    fn argument_address(&mut self, arg: layout::Argument, offset: u32) {
        match arg {
            layout::Argument::Register(r) => memory::address(self.e, r, offset),
            layout::Argument::Stack(o) => {
                memory::address(self.e, 12, offset);
                self.e.store(12, o);
            }
        }
    }
    pub(super) fn return_values(
        &mut self,
        values: &[mir::ValueId],
        span: Span,
    ) -> Result<(), Diagnostic> {
        if self.abi.hidden.is_some() {
            let relay = self.return_relay;
            let start = relay.map(|_| self.e.offset(span)).transpose()?;
            if let Some(relay) = relay.filter(|_| self.emit_return_relay) {
                relay.write_parent(self.e, self.frame.incoming[0]);
            } else {
                for (n, value) in values.iter().enumerate() {
                    self.e.load(5, self.frame.incoming[0]);
                    self.e.immediate(2, self.abi.return_offsets[n]);
                    self.e.emit(0, 5, 5, 2, 0);
                    if layout::copy_by_leaves(&self.p.types, self.ty(*value)) {
                        memory::address(self.e, 4, self.frame.value(*value));
                        memory::copy(self.e, &self.p.types, self.ty(*value), span)?;
                    } else {
                        self.load(*value, 1);
                        let ty = layout::scalar(&self.p.types, self.ty(*value), span)?;
                        if ty.size == 8 {
                            self.load_word(*value, 1, 2);
                        }
                        memory::write(self.e, 1, 5, 0, ty);
                    }
                }
            }
            if let Some(start) = start {
                let end = self.e.offset(span)?;
                self.record_aggregate_accesses(start, end, DebugOperation::Source, span);
            }
        } else {
            let mut reg = 1;
            for value in values {
                for word in 0..layout::words(&self.p.types, self.ty(*value)) {
                    self.load_word(*value, word, reg);
                    reg += 1;
                }
            }
        }
        Ok(())
    }
}
