//! Kagura relocation and contiguous-memory layout, independent of MIR and container encoding.
use crate::ir::object::{Object, RelocationKind, SectionKind};
use ond_protocol::debug::{DebugInfo, DebugObject, DebugRange, FunctionDebug, UnwindRow};
use std::collections::BTreeMap;
mod executable;
mod gc;
pub(crate) mod interface_tables;
mod symbols;
pub use executable::self_boot_prefix;
#[cfg(test)]
mod tests;
mod thunks;
mod validate;

pub use ond_protocol::link::{LinkPlan, LinkedImage, LinkedSection, MemoryRegion};

#[derive(Debug, Clone)]
pub struct LinkedOutput {
    pub image: LinkedImage,
    pub debug: DebugInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkError {
    pub message: String,
}
impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for LinkError {}
fn link_error(message: impl Into<String>) -> LinkError {
    LinkError {
        message: message.into(),
    }
}

pub fn link_objects(objects: &[Object], plan: &LinkPlan) -> Result<LinkedImage, LinkError> {
    Ok(link_objects_with_debug(objects, &[], plan)?.image)
}

pub fn link_objects_with_debug(
    objects: &[Object],
    debug_objects: &[DebugObject],
    plan: &LinkPlan,
) -> Result<LinkedOutput, LinkError> {
    link_with_ownership(objects, debug_objects, None, plan, None)
}

/// Link object/debug pairs with an explicit owning object for every record.
pub fn link_object_pairs_with_debug(
    pairs: &[(&Object, &DebugObject)],
    plan: &LinkPlan,
) -> Result<LinkedOutput, LinkError> {
    let objects = pairs
        .iter()
        .map(|(object, _)| (*object).clone())
        .collect::<Vec<_>>();
    let debug = pairs
        .iter()
        .map(|(_, debug)| (*debug).clone())
        .collect::<Vec<_>>();
    let ownership = (0..pairs.len()).collect::<Vec<_>>();
    link_with_ownership(&objects, &debug, Some(&ownership), plan, None)
}

/// Resolve all addresses after reserving the ONDX header/table and optional boot prefix.
pub fn link_executable_pairs_with_debug(
    pairs: &[(&Object, &DebugObject)],
    plan: &LinkPlan,
    prefix_size: u32,
) -> Result<(LinkedOutput, ond_protocol::executable::Executable), LinkError> {
    let objects = pairs.iter().map(|(o, _)| (*o).clone()).collect::<Vec<_>>();
    let debug = pairs.iter().map(|(_, d)| (*d).clone()).collect::<Vec<_>>();
    let ownership = (0..pairs.len()).collect::<Vec<_>>();
    let output = link_with_ownership(&objects, &debug, Some(&ownership), plan, Some(prefix_size))?;
    let image = executable::wire(&output.image, plan, prefix_size)?;
    Ok((output, image))
}

fn link_with_ownership(
    objects: &[Object],
    debug_objects: &[DebugObject],
    ownership: Option<&[usize]>,
    plan: &LinkPlan,
    executable_prefix: Option<u32>,
) -> Result<LinkedOutput, LinkError> {
    validate::validate(objects)?;
    let directory = gc::directory(objects, plan)?;
    let uses_gc = directory.is_some();
    let selectors = interface_tables::selectors(objects, plan)?;
    let mut with_metadata = Vec::new();
    let objects = if uses_gc || selectors.is_some() {
        with_metadata.extend_from_slice(objects);
        with_metadata.extend(directory);
        with_metadata.extend(selectors);
        &with_metadata
    } else {
        objects
    };
    let ram_size = plan.memory_size;
    let stack_size = plan.stack_size;
    let memory_end = plan
        .memory_base
        .checked_add(ram_size)
        .ok_or_else(|| link_error("memory region address overflow"))?;
    if ram_size == 0 || stack_size == 0 || stack_size >= ram_size {
        return Err(link_error("invalid RAM/stack configuration"));
    }
    if !plan.memory_base.is_multiple_of(4)
        || !memory_end.is_multiple_of(4)
        || !stack_size.is_multiple_of(4)
    {
        return Err(link_error("memory/stack must be word-aligned"));
    }
    let readonly_end = if let Some(r) = plan.read_only {
        let end = r
            .base
            .checked_add(r.size)
            .ok_or_else(|| link_error("read-only address overflow"))?;
        if r.size == 0
            || r.base % 4 != 0
            || end % 4 != 0
            || (r.base < memory_end && end > plan.memory_base)
        {
            return Err(link_error("invalid or overlapping read-only region"));
        }
        Some(end)
    } else {
        None
    };
    let mut section_offsets = BTreeMap::<(usize, SectionKind), u32>::new();
    let mut linked_sections = Vec::<LinkedSection>::new();

    for kind in [
        SectionKind::Text,
        SectionKind::Rodata,
        SectionKind::Data,
        SectionKind::Bss,
    ] {
        let inputs = objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| {
                object
                    .sections
                    .iter()
                    .find(|section| section.kind == kind)
                    .map(|section| (index, section))
            })
            .collect::<Vec<_>>();
        if inputs.is_empty() {
            continue;
        }

        let alignment = inputs
            .iter()
            .map(|(_, section)| section.alignment.max(4))
            .max()
            .unwrap_or(4);
        let mut cursor = 0u32;
        let mut data = Vec::new();

        for (index, section) in inputs {
            cursor = align_up(cursor, section.alignment.max(4))?;
            let next = cursor
                .checked_add(section.memory_size)
                .ok_or_else(|| link_error("linked section size overflow"))?;
            let capacity = if matches!(kind, SectionKind::Text | SectionKind::Rodata) {
                plan.read_only.map_or(ram_size - stack_size, |r| r.size)
            } else {
                ram_size - stack_size
            };
            if kind != SectionKind::Bss && next > capacity {
                return Err(link_error("section does not fit in target region"));
            }
            if kind != SectionKind::Bss {
                if cursor as usize > data.len() {
                    data.resize(cursor as usize, 0);
                }
                data.extend_from_slice(&section.data);
                if kind == SectionKind::Data && section.memory_size as usize > section.data.len() {
                    data.resize(
                        data.len() + (section.memory_size as usize - section.data.len()),
                        0,
                    );
                }
            }
            section_offsets.insert((index, kind), cursor);
            cursor = cursor
                .checked_add(section.memory_size)
                .ok_or_else(|| link_error("linked section size overflow"))?;
        }

        linked_sections.push(LinkedSection {
            kind,
            alignment,
            load_address: 0,
            memory_size: cursor,
            data,
        });
    }

    let mut load_cursor = if plan.read_only.is_some() {
        plan.memory_base.max(4)
    } else {
        plan.memory_base
    };
    let mut rom_cursor = plan.read_only.map_or(0, |r| r.base);
    if let Some(prefix) = executable_prefix {
        load_cursor = executable::place(&mut linked_sections, plan, prefix)?;
    } else {
        for section in &mut linked_sections {
            if plan.read_only.is_some()
                && matches!(section.kind, SectionKind::Text | SectionKind::Rodata)
            {
                rom_cursor = align_up(rom_cursor, section.alignment)?;
                section.load_address = rom_cursor;
                rom_cursor = rom_cursor
                    .checked_add(section.memory_size)
                    .ok_or_else(|| link_error("read-only size overflow"))?;
                if rom_cursor > readonly_end.unwrap() {
                    return Err(link_error("read-only image does not fit"));
                }
                continue;
            }
            load_cursor = align_up(load_cursor, section.alignment)?;
            section.load_address = load_cursor;
            load_cursor = load_cursor
                .checked_add(section.memory_size)
                .ok_or_else(|| link_error("linked image address overflow"))?;
        }
    }

    let stack_bottom = plan
        .memory_base
        .checked_add(ram_size)
        .and_then(|end| end.checked_sub(stack_size))
        .ok_or_else(|| link_error("invalid RAM/stack configuration"))?;
    load_cursor = align_up(load_cursor, 4)?;
    if load_cursor > stack_bottom {
        return Err(link_error("final image does not fit before stack"));
    }

    let resolved = symbols::Symbols::build(
        objects,
        &section_offsets,
        &linked_sections,
        plan,
        load_cursor,
        stack_bottom,
        uses_gc.then_some(memory_end),
    )?;
    let mut slot_interiors = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        for r in &o.relocations {
            if matches!(r.kind, RelocationKind::CallSlot | RelocationKind::JumpSlot) {
                let base = linked_sections
                    .iter()
                    .find(|s| s.kind == r.section)
                    .unwrap()
                    .load_address;
                let start = base + section_offsets[&(i, r.section)] + r.offset;
                slot_interiors.push((start, start + 24));
            }
        }
    }

    let text_ranges: Vec<_> = linked_sections
        .iter()
        .filter(|s| s.kind == SectionKind::Text)
        .map(|s| (s.load_address, s.load_address + s.memory_size))
        .collect();
    for (object_index, object) in objects.iter().enumerate() {
        for relocation in &object.relocations {
            let section_offset = section_offsets
                .get(&(object_index, relocation.section))
                .copied()
                .unwrap_or(0);
            let linked_section = linked_sections
                .iter_mut()
                .find(|section| section.kind == relocation.section)
                .ok_or_else(|| link_error("relocation refers to missing section"))?;
            let patch_offset = section_offset
                .checked_add(relocation.offset)
                .ok_or_else(|| link_error("relocation offset overflow"))?;
            let target = resolved.resolve(object_index, &relocation.target)?;
            let effective = checked_address(target, relocation.addend)?;
            if slot_interiors
                .iter()
                .any(|&(a, b)| effective > a && effective < b)
            {
                return Err(link_error("relocation target enters branch slot interior"));
            }
            if relocation.kind != RelocationKind::Abs32
                && !text_ranges
                    .iter()
                    .any(|&(a, b)| effective >= a && effective < b)
            {
                return Err(link_error("branch target is outside executable text"));
            }
            match relocation.kind {
                RelocationKind::CallSlot | RelocationKind::JumpSlot => {
                    let target = resolved.resolve(object_index, &relocation.target)?;
                    thunks::patch(object, relocation, linked_section, patch_offset, target)?;
                }
                RelocationKind::Call16 | RelocationKind::Jump16 => {
                    let word = read_u32(linked_section, patch_offset)?;
                    let valid = match relocation.kind {
                        RelocationKind::Call16 => word & 0xffff_0000 == 0xcf00_0000,
                        RelocationKind::Jump16 => word & 0xff0f_0000 == 0xc000_0000,
                        _ => unreachable!(),
                    };
                    if !valid {
                        return Err(link_error("invalid branch relocation instruction"));
                    }
                    let target = resolved.resolve(object_index, &relocation.target)?;
                    patch_branch_imm(linked_section, patch_offset, target, relocation.addend)?;
                }
                RelocationKind::Abs32 => {
                    let target = resolved.resolve(object_index, &relocation.target)?;
                    patch_u32(
                        linked_section,
                        patch_offset,
                        checked_address(target, relocation.addend)?,
                    )?;
                }
            }
        }
    }

    if !objects.iter().flat_map(|o| &o.symbols).any(|s| {
        s.name == plan.entry_symbol
            && s.binding == crate::ir::object::SymbolBinding::Exported
            && s.kind == crate::ir::object::SymbolKind::Function
    }) {
        return Err(link_error("missing executable exported entry symbol"));
    }
    let entry_point = resolved
        .exports
        .get(&plan.entry_symbol)
        .copied()
        .ok_or_else(|| link_error("missing startup entry symbol"))?;

    let mut functions = Vec::new();
    let mut ranges = Vec::new();
    for (debug_index, debug) in debug_objects.iter().enumerate() {
        if debug.functions.is_empty() && debug.ranges.is_empty() {
            continue;
        }
        let object_index = if let Some(ownership) = ownership {
            ownership[debug_index]
        } else {
            let candidates = objects
                .iter()
                .enumerate()
                .filter(|(_, object)| {
                    debug
                        .functions
                        .iter()
                        .map(|function| &function.symbol)
                        .chain(debug.ranges.iter().map(|range| &range.function))
                        .all(|name| {
                            object.symbols.iter().any(|symbol| {
                                &symbol.name == name && symbol.section == Some(SectionKind::Text)
                            })
                        })
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            match candidates.as_slice() {
                [index] => *index,
                _ => return Err(link_error("debug data has no unique owning object")),
            }
        };
        for function in &debug.functions {
            validate_debug_source(function.source.as_ref())?;
            let end = function
                .offset
                .checked_add(function.size)
                .ok_or_else(|| link_error("debug function extent overflow"))?;
            let object = &objects[object_index];
            if function.section != SectionKind::Text
                || function.size == 0
                || function.offset % 4 != 0
                || function.size % 4 != 0
                || !object.symbols.iter().any(|symbol| {
                    symbol.name == function.symbol
                        && symbol.kind == crate::ir::object::SymbolKind::Function
                        && symbol.section == Some(SectionKind::Text)
                        && symbol.offset == function.offset
                        && symbol.size == function.size
                })
                || function.frame_size % 4 != 0
                || (function.return_address_offset != 0
                    && (function.return_address_offset % 4 != 0
                        || function
                            .return_address_offset
                            .checked_add(4)
                            .is_none_or(|end| end > function.frame_size)))
            {
                return Err(link_error("invalid debug function"));
            }
            let mut positions = std::collections::BTreeSet::new();
            for row in &function.unwind {
                if row.offset < function.offset
                    || row.offset > end
                    || row.offset % 4 != 0
                    || !positions.insert(row.offset)
                    || row.cfa_sp_offset % 4 != 0
                    || row.cfa_sp_offset > function.frame_size
                    || matches!(row.return_address, ond_protocol::debug::ReturnAddressLocation::StackOffset(offset) if offset % 4 != 0 || offset.checked_add(4).is_none_or(|end| end > row.cfa_sp_offset))
                {
                    return Err(link_error("invalid debug unwind row"));
                }
            }
            if let Some(row) = function.unwind.iter().min_by_key(|row| row.offset)
                && (row.offset != function.offset
                    || row.cfa_sp_offset != 0
                    || row.return_address
                        != ond_protocol::debug::ReturnAddressLocation::LinkRegister)
            {
                return Err(link_error("invalid initial debug unwind row"));
            }
            validate_debug_extent(
                &objects[object_index],
                function.section,
                function.offset,
                function
                    .offset
                    .checked_add(function.size)
                    .ok_or_else(|| link_error("debug function extent overflow"))?,
            )?;
            let base = debug_base(
                object_index,
                function.section,
                &section_offsets,
                &linked_sections,
            )?;
            let address = base
                .checked_add(function.offset)
                .ok_or_else(|| link_error("debug function address overflow"))?;
            let mut unwind = function
                .unwind
                .iter()
                .map(|row| {
                    Ok(UnwindRow {
                        address: base
                            .checked_add(row.offset)
                            .ok_or_else(|| link_error("debug unwind address overflow"))?,
                        cfa_sp_offset: row.cfa_sp_offset,
                        return_address: row.return_address,
                    })
                })
                .collect::<Result<Vec<_>, LinkError>>()?;
            unwind.sort_by_key(|row| row.address);
            functions.push(FunctionDebug {
                symbol: function.symbol.clone(),
                address,
                size: function.size,
                frame_size: function.frame_size,
                return_address_offset: function.return_address_offset,
                source: function.source.clone(),
                unwind,
            });
        }
        for range in &debug.ranges {
            validate_debug_source(range.source.as_ref())?;
            if range.section != SectionKind::Text
                || range.start % 4 != 0
                || range.end % 4 != 0
                || range.start >= range.end
                || (range.operation == ond_protocol::debug::DebugOperation::ExplicitTrap)
                    != range.message.is_some()
                || !objects[object_index].symbols.iter().any(|symbol| {
                    symbol.name == range.function
                        && symbol.kind == crate::ir::object::SymbolKind::Function
                        && symbol.section == Some(SectionKind::Text)
                        && range.start >= symbol.offset
                        && symbol
                            .offset
                            .checked_add(symbol.size)
                            .is_some_and(|end| range.end <= end)
                })
            {
                return Err(link_error("invalid debug range"));
            }
            validate_debug_extent(
                &objects[object_index],
                range.section,
                range.start,
                range.end,
            )?;
            let base = debug_base(
                object_index,
                range.section,
                &section_offsets,
                &linked_sections,
            )?;
            ranges.push(DebugRange {
                start: base
                    .checked_add(range.start)
                    .ok_or_else(|| link_error("debug range address overflow"))?,
                end: base
                    .checked_add(range.end)
                    .ok_or_else(|| link_error("debug range address overflow"))?,
                operation: range.operation,
                message: range.message.clone(),
                source: range.source.clone(),
                function: range.function.clone(),
            });
        }
    }
    functions.sort_by_key(|function| function.address);
    for pair in functions.windows(2) {
        if pair[0]
            .address
            .checked_add(pair[0].size)
            .is_none_or(|end| end > pair[1].address)
        {
            return Err(link_error("overlapping debug functions"));
        }
    }
    ranges.sort_by_key(|range| (range.start, range.end));

    let image = LinkedImage {
        build_id: String::new(),
        entry_point,
        ram_size,
        stack_size,
        sections: linked_sections,
        heap_base: load_cursor,
        stack_bottom,
        stack_top: memory_end,
        symbols: resolved.exports,
    };
    let debug = DebugInfo {
        build_id: String::new(),
        stack_bottom: image.stack_bottom,
        stack_top: image.stack_top,
        functions,
        ranges,
    };
    Ok(LinkedOutput { image, debug })
}

fn validate_debug_source(
    source: Option<&ond_protocol::debug::SourceLocation>,
) -> Result<(), LinkError> {
    if source.is_some_and(|source| source.path.is_empty() || source.line == 0 || source.column == 0)
    {
        return Err(link_error("invalid debug source location"));
    }
    Ok(())
}

fn validate_debug_extent(
    object: &Object,
    section: SectionKind,
    start: u32,
    end: u32,
) -> Result<(), LinkError> {
    let size = object
        .sections
        .iter()
        .find(|candidate| candidate.kind == section)
        .map(|candidate| candidate.memory_size)
        .ok_or_else(|| link_error("debug data refers to a missing object section"))?;
    if start > end || end > size {
        return Err(link_error("debug data is outside its object section"));
    }
    Ok(())
}

fn debug_base(
    object_index: usize,
    section: SectionKind,
    section_offsets: &BTreeMap<(usize, SectionKind), u32>,
    linked_sections: &[LinkedSection],
) -> Result<u32, LinkError> {
    let linked = linked_sections
        .iter()
        .find(|candidate| candidate.kind == section)
        .ok_or_else(|| link_error("debug data refers to a missing linked section"))?;
    linked
        .load_address
        .checked_add(
            section_offsets
                .get(&(object_index, section))
                .copied()
                .ok_or_else(|| link_error("debug data refers to a missing object section"))?,
        )
        .ok_or_else(|| link_error("debug section address overflow"))
}

fn patch_branch_imm(
    section: &mut LinkedSection,
    patch_offset: u32,
    target_address: u32,
    addend: i32,
) -> Result<(), LinkError> {
    let site_address = section
        .load_address
        .checked_add(patch_offset)
        .ok_or_else(|| link_error("branch patch address overflow"))?;
    let target_address = checked_address(target_address, addend)?;
    let next_address = site_address
        .checked_add(4)
        .ok_or_else(|| link_error("branch next address overflow"))?;
    let diff = i64::from(target_address) - i64::from(next_address);
    if diff % 4 != 0 {
        return Err(link_error("branch relocation target is not word-aligned"));
    }
    let imm = diff / 4;
    if !(i16::MIN as i64..=i16::MAX as i64).contains(&imm) {
        return Err(link_error("branch relocation out of range"));
    }
    let word = read_u32(section, patch_offset)?;
    let patched = (word & 0xFFFF_0000) | ((imm as i16 as u16) as u32);
    write_u32(section, patch_offset, patched)
}

fn patch_u32(section: &mut LinkedSection, patch_offset: u32, value: u32) -> Result<(), LinkError> {
    write_u32(section, patch_offset, value)
}

pub(crate) fn read_u32(section: &LinkedSection, offset: u32) -> Result<u32, LinkError> {
    let start = offset as usize;
    let bytes = section
        .data
        .get(start..start + 4)
        .ok_or_else(|| link_error("relocation patch out of bounds"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn write_u32(section: &mut LinkedSection, offset: u32, value: u32) -> Result<(), LinkError> {
    let start = offset as usize;
    let bytes = section
        .data
        .get_mut(start..start + 4)
        .ok_or_else(|| link_error("relocation patch out of bounds"))?;
    bytes.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn align_up(value: u32, alignment: u32) -> Result<u32, LinkError> {
    if alignment <= 1 {
        Ok(value)
    } else {
        let rounded = u64::from(value).div_ceil(u64::from(alignment)) * u64::from(alignment);
        u32::try_from(rounded).map_err(|_| link_error("linked alignment overflow"))
    }
}
fn checked_address(target: u32, addend: i32) -> Result<u32, LinkError> {
    u32::try_from(i64::from(target) + i64::from(addend))
        .map_err(|_| link_error("relocation target address overflow"))
}

#[cfg(test)]
mod executable_tests;
