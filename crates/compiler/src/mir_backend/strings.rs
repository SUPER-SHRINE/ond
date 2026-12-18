//! Byte sequence operations for three-word string descriptors.
use super::{function::Context, slices, *};
use mir::{Instruction, TypeId, ValueId};
use ond_protocol::debug::DebugOperation;
use std::collections::BTreeMap;

const BASE: u32 = 0;
const START: u32 = 4;
const LENGTH: u32 = 8;
const CAPACITY: u32 = 12;

#[derive(Default)]
pub(super) struct Literals(BTreeMap<Vec<u8>, String>);

impl Literals {
    pub(super) fn symbol(&mut self, bytes: &[u8]) -> &str {
        let name = format!("\u{1}ond.string.{}", self.0.len());
        self.0.entry(bytes.to_vec()).or_insert(name)
    }

    pub(super) fn write(
        &self,
        rodata: &mut Section,
        symbols: &mut Vec<Symbol>,
    ) -> Result<(), Diagnostic> {
        let overflow = || error(Span::synthetic(), "string data exceeds 32-bit size");
        for (bytes, name) in &self.0 {
            let offset = rodata.memory_size;
            let size = u32::try_from(bytes.len()).map_err(|_| overflow())?;
            rodata.memory_size = offset.checked_add(size).ok_or_else(overflow)?;
            rodata.data.extend_from_slice(bytes);
            symbols.push(Symbol {
                name: name.clone(),
                binding: SymbolBinding::Local,
                kind: SymbolKind::Object,
                section: Some(SectionKind::Rodata),
                offset,
                size,
            });
        }
        Ok(())
    }
}

impl Context<'_> {
    pub(super) fn string_literal(
        &mut self,
        i: &Instruction,
        bytes: &[u8],
    ) -> Result<(), Diagnostic> {
        let result = self.frame.value(i.results[0]);
        if bytes.is_empty() {
            self.e.store(0, result + BASE);
        } else {
            let symbol = self.e.strings.symbol(bytes).to_owned();
            self.e.symbol(1, &symbol, i.span)?;
            self.e.store(1, result + BASE);
        }
        self.e.store(0, result + START);
        self.e.immediate(
            1,
            u32::try_from(bytes.len()).map_err(|_| error(i.span, "string literal is too large"))?,
        );
        self.e.store(1, result + LENGTH);
        Ok(())
    }

    pub(super) fn string_index(
        &mut self,
        i: &Instruction,
        base: ValueId,
        index: ValueId,
    ) -> Result<(), Diagnostic> {
        self.load(index, 3);
        self.load_word(base, 2, 2);
        self.e.emit(13, 4, 3, 2, 6); // index >= length
        self.slice_trap(i, 4, DebugOperation::BoundsCheck, None)?;
        self.byte_address(self.frame.value(base), 2, 0);
        self.e.emit(4, 1, 2, 3, 0);
        Ok(())
    }

    pub(super) fn string_equal(&mut self, i: &Instruction, lhs: ValueId, rhs: ValueId) {
        let different = self.e.label();
        let equal = self.e.label();
        let compare = self.e.label();
        let done = self.e.label();
        self.load_word(lhs, 2, 3);
        self.load_word(rhs, 2, 4);
        self.e.emit(13, 4, 3, 4, 0);
        self.e.near_branch(4, different, i.span);
        self.e.near_branch(3, equal, i.span);
        self.byte_address(self.frame.value(lhs), 1, 0);
        self.byte_address(self.frame.value(rhs), 2, 0);
        self.e.bind(compare);
        self.e.emit(4, 4, 1, 0, 0);
        self.e.emit(4, 5, 2, 0, 0);
        self.e.emit(13, 4, 4, 5, 0);
        self.e.near_branch(4, different, i.span);
        self.e.emit(0, 1, 1, 0, 1);
        self.e.emit(0, 2, 2, 0, 1);
        self.e.emit(0, 3, 3, 0, -1);
        self.e.near_branch(3, equal, i.span);
        self.e.near_branch(0, compare, i.span);
        self.e.bind(different);
        self.e.immediate(1, 0);
        self.e.near_branch(0, done, i.span);
        self.e.bind(equal);
        self.e.immediate(1, 1);
        self.e.bind(done);
    }

    pub(super) fn string_concat(
        &mut self,
        i: &Instruction,
        lhs: ValueId,
        rhs: ValueId,
    ) -> Result<(), Diagnostic> {
        let result = self.frame.value(i.results[0]);
        self.load_word(lhs, 2, 2);
        self.load_word(rhs, 2, 3);
        self.e.emit(0, 1, 2, 3, 0);
        self.e.emit(13, 4, 1, 2, 2);
        self.slice_trap(
            i,
            4,
            DebugOperation::ExplicitTrap,
            Some("string length overflow"),
        )?;

        let done = self.e.label();
        self.init_bytes(i, result, 0, done)?;
        self.e.load(1, result + BASE);
        self.copy_bytes(i, lhs, 0)?;
        self.e.load(1, result + BASE);
        self.load_word(lhs, 2, 3);
        self.e.emit(0, 1, 1, 3, 0);
        self.copy_bytes(i, rhs, 0)?;
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn here(
        &mut self,
        i: &Instruction,
        path: ValueId,
        line: u32,
    ) -> Result<(), Diagnostic> {
        // A space, brackets, and at most ten decimal digits.
        const SUFFIX_MAX: i16 = 13;
        let result = self.frame.value(i.results[0]);
        let done = self.e.label();
        self.load_word(path, 2, 2);
        self.e.emit(0, 1, 2, 0, SUFFIX_MAX);
        self.e.emit(13, 4, 1, 2, 2);
        self.slice_trap(
            i,
            4,
            DebugOperation::ExplicitTrap,
            Some("string length overflow"),
        )?;
        self.init_bytes(i, result, 0, done)?;
        self.copy_bytes(i, path, 0)?;
        self.e.load(1, result + BASE);
        self.load_word(path, 2, 2);
        self.e.emit(0, 1, 1, 2, 0);
        self.e.immediate(2, line);
        self.e.call(&runtime::Helper::HereSuffix.symbol(), i.span)?;
        self.load_word(path, 2, 2);
        self.e.emit(0, 1, 1, 2, 0);
        self.e.store(1, result + LENGTH);
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn string_convert(
        &mut self,
        i: &Instruction,
        value: ValueId,
    ) -> Result<(), Diagnostic> {
        let result = self.frame.value(i.results[0]);
        let to_slice = matches!(
            self.p.types.underlying_kind(self.ty(i.results[0])),
            Some(mir::TypeKind::Slice(_))
        );
        let prefix = if to_slice { slices::BACKING_PREFIX } else { 0 };
        let done = self.e.label();
        self.load_word(value, 2, 1);
        self.init_bytes(i, result, prefix, done)?;
        if to_slice {
            self.e.load(2, result + CAPACITY);
            self.e.emit(11, 2, 1, 0, 0);
            self.e.emit(0, 1, 1, 0, prefix as i16);
        }
        self.copy_bytes(i, value, if to_slice { 0 } else { slices::BACKING_PREFIX })?;
        self.e.bind(done);
        Ok(())
    }

    // r1 holds the byte length on entry and the newly allocated base on success.
    fn init_bytes(
        &mut self,
        i: &Instruction,
        result: u32,
        prefix: u32,
        empty: usize,
    ) -> Result<(), Diagnostic> {
        self.e.store(0, result + BASE);
        self.e.store(0, result + START);
        self.e.store(1, result + LENGTH);
        if prefix != 0 {
            self.e.store(1, result + CAPACITY);
        }
        self.e.near_branch(1, empty, i.span);
        self.e.immediate(2, slices::MAX_PAYLOAD - prefix);
        self.e.emit(13, 4, 2, 1, 2);
        self.slice_trap(
            i,
            4,
            DebugOperation::ExplicitTrap,
            Some("byte storage size overflow"),
        )?;
        self.e.emit(0, 1, 1, 0, prefix as i16);
        self.allocate_backing(i, TypeId::U8)?;
        self.e.store(1, result + BASE);
        Ok(())
    }

    fn byte_address(&mut self, slot: u32, register: u8, prefix: u32) {
        self.e.load(4, slot + START);
        self.e.load(register, slot + BASE);
        self.e.emit(0, register, register, 4, prefix as i16);
    }

    fn copy_bytes(
        &mut self,
        i: &Instruction,
        source: ValueId,
        prefix: u32,
    ) -> Result<(), Diagnostic> {
        self.byte_address(self.frame.value(source), 2, prefix);
        self.load_word(source, 2, 3);
        self.e.call(&runtime::Helper::SliceCopy.symbol(), i.span)
    }
}
