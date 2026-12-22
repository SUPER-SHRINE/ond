//! Validate static dispatch tables and give each method selector a distinct address.
use super::{LinkError, LinkPlan, Object, RelocationKind, SectionKind, link_error};
use crate::ir::object::{Relocation, Section, Symbol, SymbolBinding, SymbolKind};
use std::collections::{BTreeMap, BTreeSet};

const NAMESPACE: &str = "\u{1}ond.interface.";
pub(crate) const SELECTOR_PREFIX: &str = "\u{1}ond.interface.selector.";
pub(crate) const TABLE_PREFIX: &str = "\u{1}ond.interface.table.";
pub(crate) const ADAPTER_PREFIX: &str = "\u{1}ond.interface.adapter.";

pub(super) fn selectors(objects: &[Object], plan: &LinkPlan) -> Result<Option<Object>, LinkError> {
    if [
        &plan.entry_symbol,
        &plan.heap_base_symbol,
        &plan.stack_bottom_symbol,
    ]
    .into_iter()
    .any(|name| name.starts_with(NAMESPACE))
    {
        return Err(link_error("link plan uses a reserved interface symbol"));
    }
    let mut names = BTreeSet::new();
    for object in objects {
        validate_object(object, &mut names)?;
    }
    if names.is_empty() {
        return Ok(None);
    }

    let size = u32::try_from(names.len())
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| link_error("interface selector storage size overflow"))?;
    let symbols = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| Symbol {
            name: name.into(),
            binding: SymbolBinding::Exported,
            kind: SymbolKind::Object,
            section: Some(SectionKind::Rodata),
            offset: index as u32 * 4,
            size: 4,
        })
        .collect();
    Ok(Some(Object {
        name: format!("{NAMESPACE}selectors"),
        sections: vec![Section {
            kind: SectionKind::Rodata,
            alignment: 4,
            memory_size: size,
            data: vec![0; size as usize],
        }],
        symbols,
        relocations: Vec::new(),
    }))
}

// Called after the common Object checks establish valid symbol and relocation bounds.
fn validate_object<'a>(
    object: &'a Object,
    selectors: &mut BTreeSet<&'a str>,
) -> Result<(), LinkError> {
    let invalid = |what: &str| link_error(format!("object {}: invalid {what}", object.name));
    let mut tables = Vec::new();
    let mut symbols = BTreeSet::new();
    for symbol in &object.symbols {
        let name = symbol.name.as_str();
        if !name.starts_with(NAMESPACE) {
            continue;
        }
        if let Some(suffix) = name.strip_prefix(TABLE_PREFIX) {
            if suffix.is_empty()
                || symbol.binding != SymbolBinding::Local
                || symbol.kind != SymbolKind::Object
                || symbol.section != Some(SectionKind::Rodata)
                || !symbol.offset.is_multiple_of(4)
                || symbol.size < 12
                || !(symbol.size - 4).is_multiple_of(8)
            {
                return Err(invalid("interface table symbol"));
            }
            tables.push((symbol, suffix));
        } else if let Some(suffix) = name.strip_prefix(ADAPTER_PREFIX) {
            if suffix.is_empty()
                || symbol.binding != SymbolBinding::Local
                || symbol.kind != SymbolKind::Function
                || symbol.section != Some(SectionKind::Text)
                || symbol.size == 0
                || !symbol.size.is_multiple_of(4)
            {
                return Err(invalid("interface adapter symbol"));
            }
        } else {
            if symbol.binding != SymbolBinding::Imported
                || symbol.kind != SymbolKind::Object
                || !valid_selector(name)
            {
                return Err(invalid("reserved interface symbol"));
            }
            selectors.insert(name);
        }
        symbols.insert(name);
    }

    let mut table_slots = BTreeSet::new();
    let mut table_adapters = BTreeSet::new();
    if !tables.is_empty() {
        let rodata = object
            .sections
            .iter()
            .find(|section| section.kind == SectionKind::Rodata && section.alignment >= 4)
            .ok_or_else(|| invalid("interface table section"))?;
        let relocations = object
            .relocations
            .iter()
            .filter(|relocation| relocation.section == SectionKind::Rodata)
            .map(|relocation| (relocation.offset, relocation))
            .collect::<BTreeMap<_, _>>();
        tables.sort_unstable_by_key(|(symbol, _)| symbol.offset);
        let mut end = 0;
        for (table, suffix) in tables {
            if table.offset < end || relocations.contains_key(&table.offset) {
                return Err(invalid("interface table extent"));
            }
            end = table.offset + table.size;
            let bytes = &rodata.data[table.offset as usize..end as usize];
            let count = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            if count != (table.size - 4) / 8 {
                return Err(invalid("interface table count"));
            }
            let mut previous = "";
            for (index, pair) in bytes[4..].chunks_exact(8).enumerate() {
                let offset = table.offset + 4 + index as u32 * 8;
                let (Some(selector), Some(adapter)) =
                    (relocations.get(&offset), relocations.get(&(offset + 4)))
                else {
                    return Err(invalid("interface table relocation"));
                };
                let adapter_name = format!("{ADAPTER_PREFIX}{suffix}.{index}");
                let key = selector.target.as_str();
                if pair != [0; 8]
                    || !is_address(selector)
                    || !is_address(adapter)
                    || !valid_selector(key)
                    || previous >= key
                    || adapter.target != adapter_name
                    || !symbols.contains(adapter_name.as_str())
                {
                    return Err(invalid("interface table entry"));
                }
                selectors.insert(key);
                previous = key;
                table_slots.extend([offset, offset + 4]);
                table_adapters.insert(adapter.target.as_str());
            }
        }
    }

    for relocation in &object.relocations {
        let target = relocation.target.as_str();
        if !target.starts_with(NAMESPACE)
            || relocation.section == SectionKind::Rodata && table_slots.contains(&relocation.offset)
        {
            continue;
        }
        if target.starts_with(ADAPTER_PREFIX)
            && relocation.section == SectionKind::Text
            && relocation.kind == RelocationKind::CallSlot
            && relocation.addend == 0
            && table_adapters.contains(target)
        {
            continue;
        }
        if relocation.section != SectionKind::Text || !is_address(relocation) {
            return Err(invalid("interface relocation"));
        }
        if valid_selector(target) {
            selectors.insert(target);
        } else if !target.starts_with(TABLE_PREFIX) || !symbols.contains(target) {
            return Err(invalid("interface relocation target"));
        }
    }
    Ok(())
}

fn is_address(relocation: &Relocation) -> bool {
    relocation.kind == RelocationKind::Abs32 && relocation.addend == 0
}

fn valid_selector(symbol: &str) -> bool {
    let Some((name, owner)) = symbol
        .strip_prefix(SELECTOR_PREFIX)
        .and_then(|suffix| suffix.split_once('.'))
    else {
        return false;
    };
    let (Some(name), Some(owner)) = (decode_hex(name), decode_hex(owner)) else {
        return false;
    };
    name.as_bytes()
        .first()
        .is_some_and(|first| first.is_ascii_uppercase() == owner.is_empty())
}

fn decode_hex(value: &str) -> Option<String> {
    if !value.len().is_multiple_of(2)
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    let bytes = (0..value.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&value[offset..offset + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).ok()
}
