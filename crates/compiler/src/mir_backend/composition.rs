//! Static method tables and the three-word interface descriptor.
use super::{function::Context, memory, *};
use crate::linker::interface_tables::{ADAPTER_PREFIX, SELECTOR_PREFIX, TABLE_PREFIX};
use mir::{InstructionKind as I, ValueId};
use ond_protocol::debug::DebugOperation;
use std::collections::BTreeMap;
use std::fmt::Write;

pub(super) fn direct_adapters(f: &mir::Function) -> BTreeMap<ValueId, String> {
    let candidates = f.blocks.iter().flat_map(|block| {
        block.instructions.windows(2).filter_map(|pair| {
            let (lookup, call) = (&pair[0], &pair[1]);
            match (&lookup.kind, &call.kind, lookup.results.as_slice()) {
                (
                    I::InterfaceLookup { value, key },
                    I::Call {
                        callee: mir::Callee::Indirect(callee),
                        ..
                    },
                    [result],
                ) if callee == result => Some((*result, *value, key)),
                _ => None,
            }
        })
    });
    let mut candidates = candidates.peekable();
    if candidates.peek().is_none() {
        return BTreeMap::new();
    }
    let uses = private_array_copy::value_uses(f);
    let mut definitions = vec![None; f.values.len()];
    for instruction in f.blocks.iter().flat_map(|block| &block.instructions) {
        if let [result] = instruction.results.as_slice() {
            definitions[result.0 as usize] = Some(&instruction.kind);
        }
    }
    candidates
        .filter_map(|(result, mut receiver, key)| {
            if uses[result.0 as usize] != 1 {
                return None;
            }
            // A narrow keeps the table from the same pack. Block parameters,
            // loaded values, and reference packs have no proven adapter here.
            loop {
                match definitions[receiver.0 as usize]? {
                    I::InterfaceNarrow { value } => receiver = *value,
                    I::InterfacePack {
                        by_reference: false,
                        table,
                        keys,
                        ..
                    } => {
                        let index = keys.iter().position(|candidate| candidate == key)?;
                        return Some((result, format!("{ADAPTER_PREFIX}{table}.{index}")));
                    }
                    _ => return None,
                }
            }
        })
        .collect()
}

fn selector(key: &mir::MethodKey) -> String {
    let mut symbol = SELECTOR_PREFIX.to_string();
    for byte in key.name.bytes() {
        write!(symbol, "{byte:02x}").unwrap();
    }
    symbol.push('.');
    for byte in key.private_owner.as_deref().unwrap_or_default().bytes() {
        write!(symbol, "{byte:02x}").unwrap();
    }
    symbol
}

pub(super) fn write_tables(
    package: &mir::Package,
    rodata: &mut Section,
    symbols: &mut Vec<Symbol>,
    relocations: &mut Vec<Relocation>,
) -> Result<(), Diagnostic> {
    for i in package
        .functions
        .iter()
        .chain(&package.initializer)
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
    {
        let mir::InstructionKind::InterfacePack { table, keys, .. } = &i.kind else {
            continue;
        };
        let overflow = || error(i.span, "interface table exceeds 32-bit size");
        let start = layout::align(
            u32::try_from(rodata.data.len()).map_err(|_| overflow())?,
            4,
            i.span,
        )?;
        let count = u32::try_from(keys.len()).map_err(|_| overflow())?;
        let size = count
            .checked_mul(8)
            .and_then(|bytes| bytes.checked_add(4))
            .ok_or_else(overflow)?;
        let end = start.checked_add(size).ok_or_else(overflow)?;
        rodata.alignment = rodata.alignment.max(4);
        rodata.data.resize(end as usize, 0);
        rodata.data[start as usize..start as usize + 4].copy_from_slice(&count.to_le_bytes());
        rodata.memory_size = end;
        symbols.push(Symbol {
            name: format!("{TABLE_PREFIX}{table}"),
            binding: SymbolBinding::Local,
            kind: SymbolKind::Object,
            section: Some(SectionKind::Rodata),
            offset: start,
            size,
        });
        for (index, key) in keys.iter().enumerate() {
            let offset = start + 4 + index as u32 * 8;
            for (target, offset) in [
                (selector(key), offset),
                (format!("{ADAPTER_PREFIX}{table}.{index}"), offset + 4),
            ] {
                relocations.push(Relocation {
                    section: SectionKind::Rodata,
                    offset,
                    kind: RelocationKind::Abs32,
                    target,
                    addend: 0,
                });
            }
        }
    }
    Ok(())
}

impl Context<'_> {
    pub(super) fn interface_pack(
        &mut self,
        i: &mir::Instruction,
        value: mir::ValueId,
        by_reference: bool,
        table: &str,
    ) -> Result<(), Diagnostic> {
        let result = self.frame.value(i.results[0]);
        if by_reference {
            self.load_word(value, 0, 1);
            let nil = self.e.label();
            let done = self.e.label();
            self.e.near_branch(1, nil, i.span);
            self.e.store(1, result);
            self.load_word(value, 1, 2);
            self.e.store(2, result + 4);
            self.e
                .symbol(3, &format!("{TABLE_PREFIX}{table}"), i.span)?;
            self.e.store(3, result + 8);
            self.e.near_branch(0, done, i.span);
            self.e.bind(nil);
            for word in 0..3 {
                self.e.store(0, result + word * 4);
            }
            self.e.bind(done);
        } else {
            let ty = self.ty(value);
            self.allocate_value(i, ty)?;
            self.e.store(1, result);
            self.e.store(0, result + 4);
            self.e.emit(0, 5, 1, 0, 0);
            memory::address(self.e, 4, self.frame.value(value));
            memory::copy(self.e, &self.p.types, ty, i.span)?;
            self.e
                .symbol(3, &format!("{TABLE_PREFIX}{table}"), i.span)?;
            self.e.store(3, result + 8);
        }
        Ok(())
    }

    pub(super) fn interface_lookup(
        &mut self,
        i: &mir::Instruction,
        value: mir::ValueId,
        key: &mir::MethodKey,
    ) -> Result<(), Diagnostic> {
        self.load_word(value, 2, 2);
        self.e.emit(13, 3, 2, 0, 0);
        let start = self.e.offset(i.span)?;
        self.e.trap_if_nonzero(3);
        let end = self.e.offset(i.span)?;
        self.record_range(
            start,
            end,
            DebugOperation::ExplicitTrap,
            Some("nil interface method call".into()),
            i.span,
        );

        self.e.emit(7, 3, 2, 0, 0);
        self.e.emit(0, 2, 2, 0, 4);
        self.e.symbol(4, &selector(key), i.span)?;
        let probe = self.e.label();
        let next = self.e.label();
        let missing = self.e.label();
        let done = self.e.label();
        self.e.bind(probe);
        self.e.near_branch(3, missing, i.span);
        self.e.emit(7, 5, 2, 0, 0);
        self.e.emit(13, 5, 5, 4, 0);
        self.e.near_branch(5, next, i.span);
        self.e.emit(7, 1, 2, 0, 4);
        self.e.near_branch(0, done, i.span);
        self.e.bind(next);
        self.e.emit(0, 2, 2, 0, 8);
        self.e.emit(0, 3, 3, 0, -1);
        self.e.near_branch(0, probe, i.span);
        self.e.bind(missing);
        self.e.trap();
        self.e.bind(done);
        self.e.immediate(2, 0);
        Ok(())
    }
}
