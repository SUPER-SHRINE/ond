//! One-word buffer handles reference managed descriptors, with explicitly released bytes.
use super::{function::Context, *};
use mir::{Instruction, ValueId};
use ond_protocol::debug::DebugOperation;

impl Context<'_> {
    pub(super) fn buffer_alloc(
        &mut self,
        i: &Instruction,
        size: ValueId,
    ) -> Result<(), Diagnostic> {
        self.load(size, 1);
        let done = self.e.label();
        self.e.near_branch(1, done, i.span);
        self.e.immediate(2, 1); // Manual block, with no owning stack frame.
        self.call_allocator(i, runtime::Helper::BufferAlloc)?;
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn buffer_free(&mut self, handle: ValueId, span: Span) -> Result<(), Diagnostic> {
        self.load(handle, 2);
        let done = self.e.label();
        self.e.near_branch(2, done, span);
        self.checked_buffer_data(2, 4, "buffer has been freed", span)?;
        self.e.emit(11, 0, 2, 0, 0); // Invalidate every alias through the descriptor.
        self.e.emit(7, 1, 4, 0, -8);
        self.e.emit(0, 1, 1, 0, -1); // Clear the allocated flag.
        self.e.emit(11, 1, 4, 0, -8);
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn buffer_len(&mut self, handle: ValueId, span: Span) -> Result<(), Diagnostic> {
        self.load(handle, 1);
        let done = self.e.label();
        self.e.near_branch(1, done, span);
        self.checked_buffer_data(1, 4, "buffer has been freed", span)?;
        self.e.emit(7, 1, 1, 0, 4);
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn buffer_raw(&mut self, handle: ValueId, span: Span) -> Result<(), Diagnostic> {
        self.load(handle, 2);
        self.e.emit(13, 3, 2, 0, 0);
        self.buffer_trap(3, DebugOperation::InvalidConversion, None, span)?;
        self.checked_buffer_data(2, 1, "buffer has been freed", span)
    }

    pub(super) fn buffer_element(
        &mut self,
        handle: ValueId,
        index: ValueId,
        span: Span,
    ) -> Result<(), Diagnostic> {
        // A byte place is resolved separately for its load and store. In a
        // compound assignment an intervening RHS may free this same handle.
        self.load(handle, 2);
        self.e.emit(13, 3, 2, 0, 0);
        self.buffer_trap(3, DebugOperation::BoundsCheck, None, span)?;
        self.checked_buffer_data(2, 4, "buffer has been freed", span)?;
        self.load(index, 1);
        self.e.emit(7, 2, 2, 0, 4);
        self.e.emit(13, 3, 1, 2, 6); // index >= length
        self.buffer_trap(3, DebugOperation::BoundsCheck, None, span)?;
        self.e.emit(0, 4, 4, 1, 0);
        Ok(())
    }

    fn checked_buffer_data(
        &mut self,
        descriptor: u8,
        output: u8,
        message: &str,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.e.emit(7, output, descriptor, 0, 0);
        self.e.emit(13, 3, output, 0, 0);
        self.buffer_trap(3, DebugOperation::ExplicitTrap, Some(message), span)
    }

    fn buffer_trap(
        &mut self,
        condition: u8,
        operation: DebugOperation,
        message: Option<&str>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let start = self.e.offset(span)?;
        self.e.trap_if_nonzero(condition);
        let end = self.e.offset(span)?;
        self.record_range(start, end, operation, message.map(str::to_owned), span);
        Ok(())
    }
}
