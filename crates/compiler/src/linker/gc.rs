//! Linker-owned GC directory and startup data, both in existing loaded sections.
use super::*;
use crate::{
    ir::object::{Relocation, Section, Symbol, SymbolBinding, SymbolKind},
    mir_backend::gc::{
        DIRECTORY, SITE_PREFIX, STACK_TOP, STATE, TABLE_PREFIX, TYPE_PREFIX, VERSION,
    },
};

pub(super) fn directory(objects: &[Object], plan: &LinkPlan) -> Result<Option<Object>, LinkError> {
    if objects
        .iter()
        .flat_map(|object| &object.symbols)
        .any(|symbol| {
            symbol.binding != SymbolBinding::Imported
                && matches!(symbol.name.as_str(), DIRECTORY | STATE)
        })
    {
        return Err(link_error(
            "object defines a reserved GC directory or state symbol",
        ));
    }
    if [
        plan.entry_symbol.as_str(),
        &plan.heap_base_symbol,
        &plan.stack_bottom_symbol,
    ]
    .into_iter()
    .any(|name| matches!(name, DIRECTORY | STATE | STACK_TOP))
    {
        return Err(link_error("link plan uses a reserved GC symbol"));
    }
    let tables = objects
        .iter()
        .map(validate_table)
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if !objects
        .iter()
        .flat_map(|o| &o.relocations)
        .any(|r| r.target == DIRECTORY)
    {
        return Ok(None);
    }
    let count = u32::try_from(tables.len())
        .ok()
        .filter(|n| *n <= (u32::MAX - 8) / 4)
        .ok_or_else(|| link_error("GC directory size overflow"))?;
    let mut data = Vec::new();
    data.extend_from_slice(&VERSION.to_le_bytes());
    data.extend_from_slice(&count.to_le_bytes());
    data.resize((8 + 4 * count) as usize, 0);
    let mut relocations = tables
        .iter()
        .enumerate()
        .map(|(n, table)| Relocation {
            section: SectionKind::Rodata,
            offset: 8 + 4 * n as u32,
            kind: RelocationKind::Abs32,
            target: table.name.clone(),
            addend: 0,
        })
        .collect::<Vec<_>>();
    // cursor, heap base, stack bottom, and initial stack pointer
    for (index, name) in [
        plan.heap_base_symbol.as_str(),
        &plan.heap_base_symbol,
        &plan.stack_bottom_symbol,
        STACK_TOP,
    ]
    .into_iter()
    .enumerate()
    {
        relocations.push(Relocation {
            section: SectionKind::Data,
            offset: index as u32 * 4,
            kind: RelocationKind::Abs32,
            target: name.to_string(),
            addend: 0,
        });
    }
    let symbol = |name: &str, section, size| Symbol {
        name: name.to_string(),
        binding: SymbolBinding::Exported,
        kind: SymbolKind::Object,
        section: Some(section),
        offset: 0,
        size,
    };
    Ok(Some(Object {
        name: DIRECTORY.into(),
        sections: vec![
            Section {
                kind: SectionKind::Rodata,
                alignment: 4,
                memory_size: data.len() as u32,
                data,
            },
            Section {
                kind: SectionKind::Data,
                alignment: 4,
                memory_size: 16,
                data: vec![0; 16],
            },
        ],
        symbols: vec![
            symbol(DIRECTORY, SectionKind::Rodata, 8 + count * 4),
            symbol(STATE, SectionKind::Data, 16),
        ],
        relocations,
    }))
}

fn validate_table(object: &Object) -> Result<Option<&Symbol>, LinkError> {
    let member = |prefix: &'static str| {
        object
            .symbols
            .iter()
            .filter(move |s| s.name.starts_with(prefix))
    };
    let mut tables = member(TABLE_PREFIX);
    let Some(table) = tables.next() else {
        if member(TYPE_PREFIX).next().is_some()
            || member(SITE_PREFIX).next().is_some()
            || object
                .relocations
                .iter()
                .any(|r| r.target == DIRECTORY || r.target == STATE)
        {
            return Err(link_error(format!(
                "object {}: missing GC table",
                object.name
            )));
        }
        return Ok(None);
    };
    let invalid = || link_error(format!("object {}: invalid GC table", object.name));
    if tables.next().is_some()
        || table.binding != SymbolBinding::Exported
        || table.name.strip_prefix(TABLE_PREFIX) != Some(object.name.as_str())
    {
        return Err(invalid());
    }
    let rodata = object
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Rodata)
        .ok_or_else(invalid)?;
    let symbols = object
        .symbols
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect::<BTreeMap<_, _>>();
    let relocations = object
        .relocations
        .iter()
        .filter(|r| r.section == SectionKind::Rodata)
        .map(|r| (r.offset, r))
        .collect::<BTreeMap<_, _>>();
    let words = |symbol: &Symbol| {
        if symbol.kind != SymbolKind::Object
            || symbol.section != Some(SectionKind::Rodata)
            || !symbol.offset.is_multiple_of(4)
            || !symbol.size.is_multiple_of(4)
        {
            return Err(invalid());
        }
        Ok(
            rodata.data[symbol.offset as usize..(symbol.offset + symbol.size) as usize]
                .chunks_exact(4)
                .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap())),
        )
    };
    let addresses = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let target = |offset| {
        let relocation = relocations.get(&offset).ok_or_else(invalid)?;
        if relocation.kind != RelocationKind::Abs32 || relocation.addend != 0 {
            return Err(invalid());
        }
        addresses.borrow_mut().insert(offset);
        symbols
            .get(relocation.target.as_str())
            .copied()
            .ok_or_else(invalid)
    };
    let mut descriptors = BTreeMap::<&str, u32>::new();
    let mut types = member(TYPE_PREFIX).collect::<Vec<_>>();
    types.sort_unstable_by_key(|symbol| symbol.offset);
    let metadata_start = types.first().map_or(table.offset, |symbol| symbol.offset);
    for ty in types {
        if ty.binding != SymbolBinding::Local || ty.offset + ty.size > table.offset {
            return Err(invalid());
        }
        let mut fields = words(ty)?;
        let child = |offset| {
            let symbol = target(ty.offset + offset)?;
            descriptors
                .get(symbol.name.as_str())
                .copied()
                .ok_or_else(invalid)
        };
        let width = match fields.next() {
            Some(1) if ty.size == 4 => 4,
            Some(2) if ty.size == 16 => {
                let count = fields.next().unwrap();
                let stride = fields.next().unwrap();
                let width = child(12)?;
                if count == 0 || stride < width || stride % 4 != 0 {
                    return Err(invalid());
                }
                (count - 1)
                    .checked_mul(stride)
                    .and_then(|n| n.checked_add(width))
                    .ok_or_else(invalid)?
            }
            Some(3) => {
                let count = fields.next().ok_or_else(invalid)?;
                if count == 0 || fields.len() as u64 != u64::from(count) * 2 {
                    return Err(invalid());
                }
                let mut width = 0;
                for (i, field) in fields.step_by(2).enumerate() {
                    if field < width || field % 4 != 0 {
                        return Err(invalid());
                    }
                    width = field
                        .checked_add(child(12 + i as u32 * 8)?)
                        .ok_or_else(invalid)?;
                }
                width
            }
            Some(4) if ty.size == 12 => {
                let stride = fields.next().unwrap();
                if stride < child(8)? || stride % 4 != 0 {
                    return Err(invalid());
                }
                // Variable-width backing descriptors can describe only heap allocations.
                continue;
            }
            _ => return Err(invalid()),
        };
        descriptors.insert(ty.name.as_str(), width);
    }
    let mut fields = words(table)?;
    let next = |fields: &mut dyn Iterator<Item = u32>| fields.next().ok_or_else(invalid);
    if next(&mut fields)? != VERSION {
        return Err(invalid());
    }
    let globals = next(&mut fields)?;
    let sites = next(&mut fields)?;
    let mut offset = table.offset + 12;
    for _ in 0..globals {
        next(&mut fields)?;
        next(&mut fields)?;
        let global = target(offset)?;
        let descriptor = target(offset + 4)?;
        if !matches!(global.section, Some(SectionKind::Data | SectionKind::Bss))
            || global.kind != SymbolKind::Object
            || global.offset % 4 != 0
            || descriptors
                .get(descriptor.name.as_str())
                .is_none_or(|width| *width > global.size)
        {
            return Err(invalid());
        }
        offset += 8;
    }
    let mut site_addresses = std::collections::BTreeSet::new();
    for _ in 0..sites {
        next(&mut fields)?;
        let frame = next(&mut fields)?;
        let ra = next(&mut fields)?;
        let roots = next(&mut fields)?;
        let site = target(offset)?;
        if site.kind != SymbolKind::Object
            || site.binding != SymbolBinding::Local
            || !site.name.starts_with(SITE_PREFIX)
            || site.section != Some(SectionKind::Text)
            || site.size != 4
            || site.offset % 4 != 0
            || !site_addresses.insert(site.offset)
            || frame < 4
            || frame % 4 != 0
            || ra % 4 != 0
            || ra > frame - 4
        {
            return Err(invalid());
        }
        offset += 16;
        for _ in 0..roots {
            let root = next(&mut fields)?;
            let empty_descriptor = next(&mut fields)?;
            let width = if relocations.contains_key(&(offset + 4)) {
                let descriptor = target(offset + 4)?;
                *descriptors
                    .get(descriptor.name.as_str())
                    .ok_or_else(invalid)?
            } else {
                if empty_descriptor != 0 {
                    return Err(invalid());
                }
                4
            };
            if root % 4 != 0
                || root.checked_add(width).is_none_or(|end| end > frame)
                || (root..root + width).contains(&ra)
            {
                return Err(invalid());
            }
            offset += 8;
        }
    }
    if fields.len() != 0
        || relocations
            .range(metadata_start..offset)
            .any(|(offset, _)| !addresses.borrow().contains(offset))
    {
        return Err(invalid());
    }
    Ok(Some(table))
}
