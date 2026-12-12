//! Kagura map handles and typed collision chains.
use super::{emit::Emitter, function::Context, memory, *};
use mir::{Instruction, TypeId, TypeTable, ValueId};
use ond_protocol::debug::DebugOperation;

const MIN_BUCKETS: u32 = 16;
const BUCKET_PREFIX: i16 = 4;
const KEY: u32 = 4;

pub(super) struct EntryLayout {
    pub key: TypeId,
    pub key_offset: u32,
    pub value: TypeId,
    pub value_offset: u32,
    size: u32,
}

impl EntryLayout {
    pub(super) fn new(types: &TypeTable, ty: TypeId, span: Span) -> Result<Self, Diagnostic> {
        let Some(mir::TypeKind::Map { key, value }) = types.underlying_kind(ty) else {
            unreachable!("validated map type");
        };
        let key_layout = layout::data(types, *key, span)?;
        let value_layout = layout::data(types, *value, span)?;
        let key_offset = layout::align(KEY, key_layout.alignment, span)?;
        let after_key = key_offset
            .checked_add(key_layout.size)
            .ok_or_else(|| error(span, "map entry layout overflow"))?;
        let value_offset = layout::align(after_key, value_layout.alignment, span)?;
        let size = value_offset
            .checked_add(value_layout.size)
            .ok_or_else(|| error(span, "map entry layout overflow"))?;
        Ok(Self {
            key: *key,
            key_offset,
            value: *value,
            value_offset,
            size,
        })
    }
}

impl Context<'_> {
    pub(super) fn map_make(&mut self, i: &Instruction) -> Result<(), Diagnostic> {
        let result = i.results[0];
        self.e.immediate(1, MIN_BUCKETS);
        if let mir::InstructionKind::MapMake { hint: Some(hint) } = i.kind {
            let picked = self.e.label();
            self.load(hint, 2);
            for capacity in [64, 256] {
                self.e.emit(13, 3, 1, 2, 2); // current count < hint
                self.e.near_branch(3, picked, i.span);
                self.e.immediate(1, capacity);
            }
            self.e.bind(picked);
        }
        // The result is excluded from this instruction's safepoint roots.
        self.store_result(result, 1);
        self.e.emit(2, 1, 1, 0, 2);
        self.e.emit(0, 1, 1, 0, 8); // count, traced bucket bases, then length
        self.allocate_backing(i, self.ty(result))?;
        self.load(result, 2);
        self.e.emit(11, 2, 1, 0, 0);
        self.store_result(result, 1);
        Ok(())
    }

    pub(super) fn map_len(&mut self, i: &Instruction, map: ValueId) {
        self.load(map, 1);
        let done = self.e.label();
        self.e.near_branch(1, done, i.span);
        self.e.emit(7, 2, 1, 0, 0);
        self.e.emit(2, 2, 2, 0, 2);
        self.e.emit(7, 1, 1, 2, BUCKET_PREFIX);
        self.e.bind(done);
    }

    pub(super) fn map_lookup(
        &mut self,
        i: &Instruction,
        map: ValueId,
        key: ValueId,
    ) -> Result<(), Diagnostic> {
        let entry = EntryLayout::new(&self.p.types, self.ty(map), i.span)?;
        let result = i.results[0];
        let slot = self.frame.value(result);
        let absent = self.e.label();
        let done = self.e.label();
        self.load(map, 1);
        self.e.branch(1, absent, i.span);
        self.map_search(i, map, key, &entry, absent)?;
        offset(self.e, 4, 6, entry.value_offset);
        if layout::copy_by_leaves(&self.p.types, entry.value) {
            memory::address(self.e, 5, slot);
            memory::copy(self.e, &self.p.types, entry.value, i.span)?;
        } else {
            memory::read(
                self.e,
                1,
                4,
                0,
                layout::scalar(&self.p.types, entry.value, i.span)?,
            );
            self.store_result(result, 1);
        }
        if let Some(ok) = i.results.get(1) {
            self.e.immediate(1, 1);
            self.store_result(*ok, 1);
        }
        self.e.branch(0, done, i.span);
        self.e.bind(absent);
        if layout::copy_by_leaves(&self.p.types, entry.value) {
            memory::address(self.e, 5, slot);
            for (at, scalar) in layout::leaves(&self.p.types, entry.value, i.span)? {
                memory::write(self.e, 0, 5, at, scalar);
            }
        } else {
            for word in 0..layout::words(&self.p.types, entry.value) {
                self.e.store(0, slot + 4 * word);
            }
        }
        if let Some(ok) = i.results.get(1) {
            self.store_result(*ok, 0);
        }
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn map_write(
        &mut self,
        i: &Instruction,
        map: ValueId,
        key: ValueId,
        value: Option<ValueId>,
    ) -> Result<(), Diagnostic> {
        let ty = self.ty(map);
        let entry = EntryLayout::new(&self.p.types, ty, i.span)?;
        let missing = self.e.label();
        let done = self.e.label();
        self.load(map, 1);
        if value.is_some() {
            self.e.emit(13, 1, 1, 0, 0);
            self.slice_trap(
                i,
                1,
                DebugOperation::ExplicitTrap,
                Some("assignment to nil map"),
            )?;
        } else {
            self.e.branch(1, done, i.span);
        }
        self.map_search(i, map, key, &entry, missing)?;
        if let Some(value) = value {
            self.copy_map_operand(i, value, entry.value_offset)?;
        } else {
            // Splice the matching entry out of the chain. No collector runs here.
            self.e.emit(7, 1, 6, 0, 0);
            self.e.emit(11, 1, 12, 0, 0);
            self.change_map_length(map, -1);
        }
        self.e.branch(0, done, i.span);
        self.e.bind(missing);
        if let Some(value) = value {
            self.map_length_slot(map);
            self.e.emit(7, 1, 4, 0, 0);
            self.e.emit(0, 1, 1, 0, 1);
            self.e.emit(13, 1, 1, 0, 0);
            self.slice_trap(
                i,
                1,
                DebugOperation::ExplicitTrap,
                Some("map length overflow"),
            )?;
            // The allocator can collect. The safepoint roots all three operands.
            self.allocate_map_entry(i, ty, entry.size)?;
            self.e.emit(0, 6, 1, 0, 0);
            self.copy_map_operand(i, key, entry.key_offset)?;
            self.copy_map_operand(i, value, entry.value_offset)?;
            self.map_bucket(i, map, key);
            self.e.emit(7, 1, 12, 0, 0);
            self.e.emit(11, 1, 6, 0, 0);
            self.e.emit(11, 6, 12, 0, 0);
            self.change_map_length(map, 1);
        }
        self.e.bind(done);
        Ok(())
    }

    // Neither the hash nor the typed copy changes r6, the current entry address.
    fn copy_map_operand(
        &mut self,
        i: &Instruction,
        value: ValueId,
        at: u32,
    ) -> Result<(), Diagnostic> {
        memory::address(self.e, 4, self.frame.value(value));
        offset(self.e, 5, 6, at);
        memory::copy(self.e, &self.p.types, self.ty(value), i.span)
    }

    fn map_length_slot(&mut self, map: ValueId) {
        self.load(map, 4);
        self.e.emit(7, 5, 4, 0, 0);
        self.e.emit(2, 5, 5, 0, 2);
        self.e.emit(0, 4, 4, 5, BUCKET_PREFIX);
    }

    fn change_map_length(&mut self, map: ValueId, change: i16) {
        self.map_length_slot(map);
        self.e.emit(7, 1, 4, 0, 0);
        self.e.emit(0, 1, 1, 0, change);
        self.e.emit(11, 1, 4, 0, 0);
    }

    // r12 holds the incoming link address and r6 the entry address on success.
    fn map_search(
        &mut self,
        i: &Instruction,
        map: ValueId,
        key: ValueId,
        entry: &EntryLayout,
        missing: usize,
    ) -> Result<(), Diagnostic> {
        let next = self.e.label();
        let different = self.e.label();
        let matched = self.e.label();
        self.map_bucket(i, map, key);
        self.e.bind(next);
        self.e.emit(7, 6, 12, 0, 0);
        self.e.branch(6, missing, i.span);
        self.map_key_equal(i, key, entry, different, matched)?;
        self.e.bind(different);
        self.e.emit(0, 12, 6, 0, 0);
        self.e.near_branch(0, next, i.span);
        self.e.bind(matched);
        Ok(())
    }

    fn map_bucket(&mut self, i: &Instruction, map: ValueId, key: ValueId) {
        let kind = self.p.types.underlying_kind(self.ty(key));
        if matches!(kind, Some(mir::TypeKind::String)) {
            self.load_word(key, 0, 2);
            self.load_word(key, 1, 3);
            self.load_word(key, 2, 4);
            self.e.emit(0, 2, 2, 3, 0);
            self.e.immediate(1, 2166136261);
            self.e.immediate(5, 16777619);
            let next = self.e.label();
            let done = self.e.label();
            self.e.bind(next);
            self.e.near_branch(4, done, i.span);
            self.e.emit(4, 3, 2, 0, 0);
            xor(self.e, 1, 3, 12);
            self.e.emit(3, 1, 1, 5, 0);
            self.e.emit(0, 2, 2, 0, 1);
            self.e.emit(0, 4, 4, 0, -1);
            self.e.near_branch(0, next, i.span);
            self.e.bind(done);
        } else {
            self.load(key, 1);
            if layout::words(&self.p.types, self.ty(key)) == 2 {
                self.load_word(key, 1, 2);
                if matches!(kind, Some(mir::TypeKind::F64)) {
                    float_magnitude(self.e, 2);
                }
                xor(self.e, 1, 2, 3);
            } else if matches!(kind, Some(mir::TypeKind::F32)) {
                float_magnitude(self.e, 1);
            }
        }
        // Mix high bits into the bucket selector, including aligned references.
        for shift in [16, 8, 4] {
            self.e.emit(2, 2, 1, 0, (0x8000u16 | shift) as i16);
            xor(self.e, 1, 2, 3);
        }
        self.load(map, 12);
        self.e.emit(7, 2, 12, 0, 0);
        self.e.emit(0, 2, 2, 0, -1);
        self.e.emit(1, 1, 1, 2, 0);
        self.e.emit(1, 1, 1, 1, 0);
        self.e.emit(2, 1, 1, 0, 2);
        self.e.emit(0, 12, 12, 1, BUCKET_PREFIX);
    }

    fn map_key_equal(
        &mut self,
        i: &Instruction,
        key: ValueId,
        entry: &EntryLayout,
        different: usize,
        matched: usize,
    ) -> Result<(), Diagnostic> {
        use mir::TypeKind;
        offset(self.e, 5, 6, entry.key_offset);
        if matches!(
            self.p.types.underlying_kind(entry.key),
            Some(TypeKind::String)
        ) {
            self.map_string_equal(i.span, key, different, matched);
            return Ok(());
        }
        let scalar = layout::scalar(&self.p.types, entry.key, i.span)?;
        self.load(key, 1);
        memory::read(self.e, 3, 5, 0, scalar);
        if scalar.size == 8 {
            self.load_word(key, 1, 2);
        }
        let kind = self.p.types.underlying_kind(entry.key);
        if matches!(kind, Some(TypeKind::F32 | TypeKind::F64)) {
            self.map_float_equal(i.span, scalar.size == 8, different, matched);
        } else {
            compare_words(self.e, i.span, scalar.size == 8, different, matched);
        }
        Ok(())
    }

    // r5 is the stored descriptor address. Compare lengths before reading bytes.
    fn map_string_equal(&mut self, span: Span, key: ValueId, different: usize, matched: usize) {
        self.load_word(key, 2, 3);
        self.e.emit(7, 4, 5, 0, 8);
        self.e.emit(13, 4, 3, 4, 0);
        self.e.near_branch(4, different, span);
        self.load_word(key, 0, 1);
        self.load_word(key, 1, 4);
        self.e.emit(0, 1, 1, 4, 0);
        self.e.emit(7, 2, 5, 0, 0);
        self.e.emit(7, 4, 5, 0, 4);
        self.e.emit(0, 2, 2, 4, 0);
        let next = self.e.label();
        self.e.bind(next);
        self.e.near_branch(3, matched, span);
        self.e.emit(4, 4, 1, 0, 0);
        self.e.emit(4, 5, 2, 0, 0);
        self.e.emit(13, 4, 4, 5, 0);
        self.e.near_branch(4, different, span);
        self.e.emit(0, 1, 1, 0, 1);
        self.e.emit(0, 2, 2, 0, 1);
        self.e.emit(0, 3, 3, 0, -1);
        self.e.near_branch(0, next, span);
    }

    fn map_float_equal(&mut self, span: Span, wide: bool, different: usize, matched: usize) {
        let high = if wide { 2 } else { 1 };
        let stored_high = high + 2;
        let infinity = if wide { 0x7ff00000 } else { 0x7f800000 };
        self.e.emit(0, 5, high, 0, 0);
        float_magnitude(self.e, 5);
        let nonzero = self.e.label();
        let zero = self.e.label();
        let compare = self.e.label();
        if wide {
            let check_high = self.e.label();
            self.e.near_branch(1, check_high, span);
            self.e.near_branch(0, nonzero, span);
            self.e.bind(check_high);
        }
        self.e.near_branch(5, zero, span);
        self.e.bind(nonzero);
        self.e.immediate(13, infinity);
        // A NaN query can never match. A bit-identical candidate cannot be
        // NaN once the query has passed these tests.
        let at_most_infinity = self.e.label();
        self.e.emit(13, 13, 13, 5, 2);
        self.e.near_branch(13, at_most_infinity, span);
        self.e.near_branch(0, different, span);
        self.e.bind(at_most_infinity);
        if wide {
            self.e.immediate(13, infinity);
            self.e.emit(13, 13, 5, 13, 0);
            self.e.near_branch(13, compare, span);
            self.e.near_branch(1, compare, span);
            self.e.near_branch(0, different, span);
        } else {
            self.e.near_branch(0, compare, span);
        }
        self.e.bind(zero);
        float_magnitude(self.e, high);
        float_magnitude(self.e, stored_high);
        self.e.bind(compare);
        compare_words(self.e, span, wide, different, matched);
    }
}

fn offset(e: &mut Emitter, out: u8, base: u8, at: u32) {
    e.immediate(out, at);
    e.emit(0, out, base, out, 0);
}

fn float_magnitude(e: &mut Emitter, reg: u8) {
    e.emit(2, reg, reg, 0, 1);
    e.emit(2, reg, reg, 0, 0x8001u16 as i16);
}

fn xor(e: &mut Emitter, a: u8, b: u8, scratch: u8) {
    e.emit(1, scratch, a, b, 0);
    e.emit(1, a, a, scratch, 0);
    e.emit(1, b, b, scratch, 0);
    e.emit(1, a, a, b, 0);
}

fn compare_words(e: &mut Emitter, span: Span, wide: bool, different: usize, matched: usize) {
    e.emit(13, 5, 1, 3, 0);
    e.near_branch(5, different, span);
    if wide {
        e.emit(13, 5, 2, 4, 0);
        e.near_branch(5, different, span);
    }
    e.near_branch(0, matched, span);
}
