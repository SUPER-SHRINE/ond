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

    pub(super) fn map_next(
        &mut self,
        i: &Instruction,
        map: ValueId,
        bucket: ValueId,
        previous: ValueId,
    ) -> Result<(), Diagnostic> {
        let entry = EntryLayout::new(&self.p.types, self.ty(map), i.span)?;
        let [next_bucket, next_entry, key, value, present] = i.results[..] else {
            unreachable!("validated map iteration results");
        };
        let scan = self.e.label();
        let advance = self.e.label();
        let found = self.e.label();
        let end = self.e.label();
        let done = self.e.label();
        self.load(map, 12);
        self.e.branch(12, end, i.span);
        self.load(bucket, 3);
        self.load(previous, 6);
        self.e.near_branch(6, scan, i.span);
        self.e.emit(7, 6, 6, 0, 0);
        self.e.near_branch(6, advance, i.span);
        self.e.near_branch(0, found, i.span);
        self.e.bind(advance);
        self.e.emit(0, 3, 3, 0, 1);
        self.e.bind(scan);
        self.e.emit(7, 2, 12, 0, 0);
        self.e.emit(13, 1, 3, 2, 2); // bucket < bucket count
        self.e.branch(1, end, i.span);
        self.e.emit(2, 2, 3, 0, 2);
        self.e.emit(7, 6, 12, 2, BUCKET_PREFIX);
        self.e.near_branch(6, advance, i.span);
        self.e.bind(found);
        self.store_result(next_bucket, 3);
        self.store_result(next_entry, 6);
        for (result, at, ty) in [
            (key, entry.key_offset, entry.key),
            (value, entry.value_offset, entry.value),
        ] {
            offset(self.e, 4, 6, at);
            memory::address(self.e, 5, self.frame.value(result));
            memory::copy(self.e, &self.p.types, ty, i.span)?;
        }
        self.e.immediate(1, 1);
        self.store_result(present, 1);
        self.e.branch(0, done, i.span);
        self.e.bind(end);
        for result in i.results.iter().copied() {
            let slot = self.frame.value(result);
            for word in 0..layout::words(&self.p.types, self.ty(result)) {
                self.e.store(0, slot + 4 * word);
            }
        }
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn reuse_iterated_map_value(&mut self, i: &Instruction, value: ValueId) {
        // The original operand instructions are lowered independently. The
        // successful MapNext already stored the u32 copy in its own frame slot.
        self.load(value, 1);
        self.store_result(i.results[0], 1);
        if let Some(ok) = i.results.get(1) {
            self.e.immediate(1, 1);
            self.store_result(*ok, 1);
        }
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
            if layout::aggregate(&self.p.types, entry.key) {
                memory::address(self.e, 4, self.frame.value(key));
                offset(self.e, 5, 6, entry.key_offset);
                self.copy_aggregate_key(entry.key, i.span)?;
            } else {
                self.copy_map_operand(i, key, entry.key_offset)?;
            }
            self.copy_map_operand(i, value, entry.value_offset)?;
            self.map_bucket(i, map, key)?;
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
        let advance = self.e.label();
        let load = self.e.label();
        let different = self.e.label();
        let matched = self.e.label();
        self.map_bucket(i, map, key)?;
        self.e.near_branch(0, load, i.span);
        self.e.bind(advance);
        self.e.emit(0, 12, 6, 0, 0);
        self.e.bind(load);
        self.e.emit(7, 6, 12, 0, 0);
        self.e.branch(6, missing, i.span);
        memory::address(self.e, 4, self.frame.value(key));
        offset(self.e, 5, 6, entry.key_offset);
        if layout::aggregate(&self.p.types, entry.key) {
            self.aggregate_key_equal(entry.key, i.span, different, matched)?;
        } else {
            equal_leaf(self.e, &self.p.types, entry.key, i.span, different, matched)?;
        }
        self.e.bind(different);
        self.e.branch(0, advance, i.span);
        self.e.bind(matched);
        Ok(())
    }

    fn map_bucket(
        &mut self,
        i: &Instruction,
        map: ValueId,
        key: ValueId,
    ) -> Result<(), Diagnostic> {
        let ty = self.ty(key);
        memory::address(self.e, 4, self.frame.value(key));
        if layout::aggregate(&self.p.types, ty) {
            self.hash_aggregate_key(ty, i.span)?;
        } else {
            hash_leaf(self.e, &self.p.types, ty, i.span)?;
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
        Ok(())
    }
}

pub(super) fn hash_leaf(
    e: &mut Emitter,
    types: &TypeTable,
    ty: TypeId,
    span: Span,
) -> Result<(), Diagnostic> {
    let kind = types.underlying_kind(ty);
    if matches!(kind, Some(mir::TypeKind::String)) {
        e.emit(7, 2, 4, 0, 0);
        e.emit(7, 3, 4, 0, 4);
        e.emit(7, 4, 4, 0, 8);
        e.emit(0, 2, 2, 3, 0);
        e.immediate(1, 2166136261);
        e.immediate(5, 16777619);
        let next = e.label();
        let done = e.label();
        e.bind(next);
        e.near_branch(4, done, span);
        e.emit(4, 3, 2, 0, 0);
        xor(e, 1, 3, 13);
        e.emit(3, 1, 1, 5, 0);
        e.emit(0, 2, 2, 0, 1);
        e.emit(0, 4, 4, 0, -1);
        e.near_branch(0, next, span);
        e.bind(done);
    } else {
        let scalar = layout::scalar(types, ty, span)?;
        memory::read(e, 1, 4, 0, scalar);
        if scalar.size == 8 {
            if matches!(kind, Some(mir::TypeKind::F64)) {
                float_magnitude(e, 2);
            }
            xor(e, 1, 2, 3);
        } else if matches!(kind, Some(mir::TypeKind::F32)) {
            float_magnitude(e, 1);
        }
    }
    Ok(())
}

// Typed leaf values enter by address in r4/r5. Keep r6 and r12 for map search.
pub(super) fn equal_leaf(
    e: &mut Emitter,
    types: &TypeTable,
    ty: TypeId,
    span: Span,
    different: usize,
    matched: usize,
) -> Result<(), Diagnostic> {
    let kind = types.underlying_kind(ty);
    if matches!(kind, Some(mir::TypeKind::String)) {
        string_equal(e, span, different, matched);
    } else {
        let scalar = layout::scalar(types, ty, span)?;
        memory::read(e, 1, 4, 0, scalar);
        memory::read(e, 3, 5, 0, scalar);
        if matches!(kind, Some(mir::TypeKind::F32 | mir::TypeKind::F64)) {
            float_equal(e, span, scalar.size == 8, different, matched);
        } else {
            compare_words(e, span, scalar.size == 8, different, matched);
        }
    }
    Ok(())
}

fn string_equal(e: &mut Emitter, span: Span, different: usize, matched: usize) {
    e.emit(7, 3, 4, 0, 8);
    e.emit(7, 2, 5, 0, 8);
    e.emit(13, 2, 3, 2, 0);
    e.near_branch(2, different, span);
    e.emit(7, 1, 4, 0, 0);
    e.emit(7, 4, 4, 0, 4);
    e.emit(0, 1, 1, 4, 0);
    e.emit(7, 2, 5, 0, 0);
    e.emit(7, 4, 5, 0, 4);
    e.emit(0, 2, 2, 4, 0);
    let next = e.label();
    e.bind(next);
    e.near_branch(3, matched, span);
    e.emit(4, 4, 1, 0, 0);
    e.emit(4, 5, 2, 0, 0);
    e.emit(13, 4, 4, 5, 0);
    e.near_branch(4, different, span);
    e.emit(0, 1, 1, 0, 1);
    e.emit(0, 2, 2, 0, 1);
    e.emit(0, 3, 3, 0, -1);
    e.near_branch(0, next, span);
}

fn float_equal(e: &mut Emitter, span: Span, wide: bool, different: usize, matched: usize) {
    let high = if wide { 2 } else { 1 };
    let stored_high = high + 2;
    let infinity = if wide { 0x7ff00000 } else { 0x7f800000 };
    e.emit(0, 5, high, 0, 0);
    float_magnitude(e, 5);
    let nonzero = e.label();
    let zero = e.label();
    let compare = e.label();
    if wide {
        let check_high = e.label();
        e.near_branch(1, check_high, span);
        e.near_branch(0, nonzero, span);
        e.bind(check_high);
    }
    e.near_branch(5, zero, span);
    e.bind(nonzero);
    e.immediate(13, infinity);
    // A NaN query can never match. A bit-identical candidate cannot be
    // NaN once the query has passed these tests.
    let at_most_infinity = e.label();
    e.emit(13, 13, 13, 5, 2);
    e.near_branch(13, at_most_infinity, span);
    e.near_branch(0, different, span);
    e.bind(at_most_infinity);
    if wide {
        e.immediate(13, infinity);
        e.emit(13, 13, 5, 13, 0);
        e.near_branch(13, compare, span);
        e.near_branch(1, compare, span);
        e.near_branch(0, different, span);
    } else {
        e.near_branch(0, compare, span);
    }
    e.bind(zero);
    float_magnitude(e, high);
    float_magnitude(e, stored_high);
    e.bind(compare);
    compare_words(e, span, wide, different, matched);
}

fn offset(e: &mut Emitter, out: u8, base: u8, at: u32) {
    e.immediate(out, at);
    e.emit(0, out, base, out, 0);
}

fn float_magnitude(e: &mut Emitter, reg: u8) {
    e.emit(2, reg, reg, 0, 1);
    e.emit(2, reg, reg, 0, 0x8001u16 as i16);
}

pub(super) fn xor(e: &mut Emitter, a: u8, b: u8, scratch: u8) {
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
