//! Code generation for four-word slice descriptors and managed backing storage.
use super::{function::Context, memory, *};
use mir::{Instruction, TypeId, ValueId};
use ond_protocol::debug::DebugOperation;

pub(super) const BACKING_PREFIX: u32 = 4;
const BASE: u32 = 0;
const START: u32 = 1;
const LENGTH: u32 = 2;
const CAPACITY: u32 = 3;
// The collector's two-word block header and rounding must also fit.
pub(super) const MAX_PAYLOAD: u32 = u32::MAX - 11;

// Facts are local to a straight-line block. Track the captured header separately
// from the variable that held it. Appending can mutate cells, never that header.
pub(super) fn in_place_appends(
    types: &mir::TypeTable,
    f: &mir::Function,
    block: &mir::BasicBlock,
) -> std::collections::BTreeSet<mir::InstructionId> {
    use mir::{InstructionKind as I, PlaceBase};
    use std::collections::{BTreeMap, BTreeSet};
    let mut plan = BTreeSet::new();
    if !block
        .instructions
        .iter()
        .any(|i| matches!(&i.kind, I::SliceAppend { spread:false, values, .. } if values.len()==1))
    {
        return plan;
    }
    let mut spare = BTreeSet::new();
    let mut constants = BTreeMap::new();
    let mut locals = BTreeSet::new();
    for i in &block.instructions {
        match &i.kind {
            I::Constant(mir::Constant::Integer { bits, .. }) => {
                constants.insert(i.results[0], *bits);
            }
            I::SliceMake { length, capacity } => {
                if let (Some(len), Some(cap)) = (constants.get(length), constants.get(capacity))
                    && len < cap
                    && *cap <= u64::from(u32::MAX)
                {
                    spare.insert(i.results[0]);
                }
            }
            I::Store {
                place,
                value,
                access: mir::AccessKind::Local,
            } if place.projections.is_empty() => {
                let PlaceBase::Local(id) = place.base else {
                    locals.clear();
                    continue;
                };
                locals.remove(&id);
                if !f.locals[id.0 as usize].address_taken && spare.contains(value) {
                    locals.insert(id);
                }
            }
            I::Load {
                place,
                access: mir::AccessKind::Local,
            } => {
                if let PlaceBase::Local(id) = place.base
                    && place.projections.is_empty()
                    && locals.contains(&id)
                {
                    spare.insert(i.results[0]);
                }
            }
            I::SliceAppend {
                slice,
                values,
                spread,
            } => {
                if !spread
                    && values.len() == 1
                    && spare.contains(slice)
                    && matches!(
                        types.underlying_kind(f.values[values[0].0 as usize].ty),
                        Some(mir::TypeKind::U32)
                    )
                {
                    plan.insert(i.id);
                }
            }
            I::Constant(_) => {}
            _ => {
                locals.clear();
                spare.clear();
                constants.clear();
            }
        }
    }
    plan
}

impl Context<'_> {
    pub(super) fn slice_element_type(&self, ty: TypeId) -> TypeId {
        let Some(mir::TypeKind::Slice(element)) = self.p.types.underlying_kind(ty) else {
            unreachable!("validated slice type");
        };
        *element
    }

    pub(super) fn slice_make(
        &mut self,
        i: &Instruction,
        length: ValueId,
        capacity: ValueId,
    ) -> Result<(), Diagnostic> {
        let result = i.results[0];
        let slot = self.frame.value(result);
        let element = self.slice_element_type(self.ty(result));
        let stride = layout::data(&self.p.types, element, i.span)?.size;
        self.load(length, 1);
        self.load(capacity, 2);
        self.e.emit(13, 3, 2, 1, 2); // capacity < length
        self.slice_trap(i, 3, DebugOperation::BoundsCheck, None)?;
        self.e.store(1, slot + 4 * LENGTH);
        self.e.store(2, slot + 4 * CAPACITY);
        self.e.store(0, slot + 4 * BASE);
        self.e.store(0, slot + 4 * START);
        let done = self.e.label();
        self.e.branch(2, done, i.span);
        self.e.emit(0, 1, 2, 0, 0);
        self.allocate_slice(i, element, stride)?;
        self.e.load(2, slot + 4 * CAPACITY);
        self.e.emit(11, 2, 1, 0, 0);
        self.e.store(1, slot + 4 * BASE);
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn slice_range(
        &mut self,
        i: &Instruction,
        slice: ValueId,
        lo: ValueId,
        hi: ValueId,
    ) -> Result<(), Diagnostic> {
        let result = self.frame.value(i.results[0]);
        self.load(lo, 1);
        self.load(hi, 2);
        self.load_word(slice, LENGTH, 3);
        self.e.emit(13, 4, 2, 1, 2); // hi < lo
        if matches!(
            self.p.types.underlying_kind(self.ty(slice)),
            Some(mir::TypeKind::String)
        ) {
            self.slice_trap(i, 4, DebugOperation::BoundsCheck, None)?;
            self.e.emit(13, 4, 3, 2, 2); // len < hi
            self.slice_trap(i, 4, DebugOperation::BoundsCheck, None)?;
        } else {
            self.e.trap_if_nonzero(4);
            self.e.emit(13, 4, 3, 2, 2); // len < hi
            self.e.trap_if_nonzero(4);
        }
        self.e.emit(1, 3, 1, 1, 0);
        self.e.emit(0, 2, 2, 3, 1); // hi - lo
        self.e.store(2, result + 4 * LENGTH);
        if matches!(
            self.p.types.underlying_kind(self.ty(slice)),
            Some(mir::TypeKind::Slice(_))
        ) {
            self.e.store(2, result + 4 * CAPACITY);
        }
        self.load_word(slice, START, 3);
        self.e.emit(0, 3, 3, 1, 0);
        self.e.store(3, result + 4 * START);
        self.load_word(slice, BASE, 3);
        self.e.store(3, result + 4 * BASE);
        Ok(())
    }

    pub(super) fn slice_append(
        &mut self,
        i: &Instruction,
        slice: ValueId,
        values: &[ValueId],
        spread: bool,
        in_place: bool,
    ) -> Result<(), Diagnostic> {
        let source = self.frame.value(slice);
        let result = self.frame.value(i.results[0]);
        let element = self.slice_element_type(self.ty(slice));
        let stride = layout::data(&self.p.types, element, i.span)?.size;
        self.load_word(slice, LENGTH, 1);
        if spread {
            self.load_word(values[0], LENGTH, 2);
        } else {
            self.e.immediate(
                2,
                u32::try_from(values.len())
                    .map_err(|_| error(i.span, "too many append operands"))?,
            );
        }
        self.e.emit(0, 3, 1, 2, 0);
        let write = self.e.label();
        if !in_place {
            self.e.emit(13, 4, 3, 1, 2); // wrapped length < old length
            self.slice_trap(
                i,
                4,
                DebugOperation::ExplicitTrap,
                Some("slice capacity overflow"),
            )?;
        }
        self.e.store(3, result + 4 * LENGTH);
        self.load_word(slice, CAPACITY, 2);
        if !in_place {
            self.e.emit(13, 4, 2, 3, 2); // old capacity < new length
            let reuse = self.e.label();

            self.e.branch(4, reuse, i.span);

            // Grow to exactly the required capacity. Only the original live range is copied.
            self.e.store(3, result + 4 * CAPACITY);
            self.e.emit(0, 1, 3, 0, 0);
            self.allocate_slice(i, element, stride)?;
            self.e.load(2, result + 4 * CAPACITY);
            self.e.emit(11, 2, 1, 0, 0);
            self.e.store(1, result + 4 * BASE);
            self.e.store(0, result + 4 * START);
            self.copy_slice_cells(i, result, 0, source, stride)?;
            self.e.branch(0, write, i.span);

            self.e.bind(reuse);
        }
        for word in [BASE, START, CAPACITY] {
            self.load_word(slice, word, 1);
            self.e.store(1, result + 4 * word);
        }
        self.e.bind(write);
        if spread {
            self.load_word(slice, LENGTH, 3);
            self.copy_slice_cells(i, result, 3, self.frame.value(values[0]), stride)?;
        } else if stride != 0 {
            for (index, value) in values.iter().enumerate() {
                self.load_word(slice, LENGTH, 3);
                let index = u32::try_from(index).expect("append operand count already checked");
                self.e.immediate(4, index);
                self.e.emit(0, 3, 3, 4, 0);
                self.slice_address(result, 3, 5, stride);
                memory::address(self.e, 4, self.frame.value(*value));
                memory::copy(self.e, &self.p.types, element, i.span)?;
            }
        }
        Ok(())
    }

    // r1 initially holds the nonzero capacity. The allocator returns the payload base in r1.
    fn allocate_slice(
        &mut self,
        i: &Instruction,
        element: TypeId,
        stride: u32,
    ) -> Result<(), Diagnostic> {
        if stride != 0 {
            self.e.immediate(2, (MAX_PAYLOAD - BACKING_PREFIX) / stride);
            self.e.emit(13, 3, 2, 1, 2);
            self.slice_trap(
                i,
                3,
                DebugOperation::ExplicitTrap,
                Some("slice allocation size overflow"),
            )?;
            self.e.immediate(2, stride);
            self.e.emit(3, 1, 1, 2, 0);
            self.e.emit(0, 1, 1, 0, BACKING_PREFIX as i16);
        } else {
            self.e.immediate(1, BACKING_PREFIX);
        }
        self.allocate_backing(i, element)
    }

    pub(super) fn slice_trap(
        &mut self,
        i: &Instruction,
        condition: u8,
        operation: DebugOperation,
        message: Option<&str>,
    ) -> Result<(), Diagnostic> {
        let start = self.e.offset(i.span)?;
        self.e.trap_if_nonzero(condition);
        let end = self.e.offset(i.span)?;
        self.record_range(start, end, operation, message.map(str::to_string), i.span);
        Ok(())
    }

    // The destination index can be r0 or r3. Address formation leaves r1..r3 intact,
    // except for the explicit output, so both addresses can be marshaled before the call.
    fn slice_address(&mut self, slot: u32, index: u8, out: u8, stride: u32) {
        self.e.load(4, slot + 4 * START);
        self.e.emit(0, 4, 4, index, 0);
        self.e.immediate(5, stride);
        self.e.emit(3, 4, 4, 5, 0);
        self.e.load(out, slot + 4 * BASE);
        self.e.emit(0, out, out, 4, BACKING_PREFIX as i16);
    }

    fn copy_slice_cells(
        &mut self,
        i: &Instruction,
        destination: u32,
        index: u8,
        source: u32,
        stride: u32,
    ) -> Result<(), Diagnostic> {
        if stride == 0 {
            return Ok(());
        }
        self.slice_address(destination, index, 1, stride);
        self.slice_address(source, 0, 2, stride);
        self.e.load(3, source + 4 * LENGTH);
        self.e.immediate(4, stride);
        self.e.emit(3, 3, 3, 4, 0);
        // This helper cannot collect or reach user code.
        self.e.call(&runtime::Helper::SliceCopy.symbol(), i.span)
    }
}
