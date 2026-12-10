use ond_compiler::linker::{LinkPlan, link_objects};
use ond_protocol::object::{
    Object, Relocation,
    RelocationKind::Abs32,
    Section,
    SectionKind::{Rodata, Text},
    Symbol,
    SymbolBinding::{Exported, Local},
    SymbolKind,
};

const TABLE: &str = "\u{1}ond.interface.table.0";
const METHOD_M: &str = "\u{1}ond.interface.selector.4d.";
const METHOD_ME: &str = "\u{1}ond.interface.selector.4d65.";
const METHOD_UNUSED: &str = "\u{1}ond.interface.selector.556e75736564.";
const ADAPTER_M: &str = "\u{1}ond.interface.adapter.0.0";
const ADAPTER_ME: &str = "\u{1}ond.interface.adapter.0.1";

fn plan() -> LinkPlan {
    LinkPlan {
        read_only: None,
        memory_base: 0x1000,
        memory_size: 0x1000,
        stack_size: 0x100,
        entry_symbol: "start".into(),
        heap_base_symbol: "heap".into(),
        stack_bottom_symbol: "stack".into(),
    }
}

fn package(name: &str, entry: bool) -> Object {
    let mut rodata = vec![0; 20];
    rodata[0] = 2;
    let symbol = |name: &str, binding, kind, section, offset, size| Symbol {
        name: name.into(),
        binding,
        kind,
        section: Some(section),
        offset,
        size,
    };
    let address = |section, offset, target: &str| Relocation {
        section,
        offset,
        kind: Abs32,
        target: target.into(),
        addend: 0,
    };
    let mut symbols = vec![
        symbol(ADAPTER_M, Local, SymbolKind::Function, Text, 0, 4),
        symbol(ADAPTER_ME, Local, SymbolKind::Function, Text, 4, 4),
        symbol(TABLE, Local, SymbolKind::Object, Rodata, 0, 20),
    ];
    if entry {
        symbols.push(symbol("start", Exported, SymbolKind::Function, Text, 8, 16));
    }
    Object {
        name: name.into(),
        sections: vec![
            Section {
                kind: Text,
                alignment: 4,
                memory_size: 24,
                data: vec![0; 24],
            },
            Section {
                kind: Rodata,
                alignment: 4,
                memory_size: 20,
                data: rodata,
            },
        ],
        symbols,
        relocations: vec![
            address(Rodata, 4, METHOD_M),
            address(Rodata, 8, ADAPTER_M),
            address(Rodata, 12, METHOD_ME),
            address(Rodata, 16, ADAPTER_ME),
            address(Text, 8, METHOD_ME),
            address(Text, 12, TABLE),
            address(Text, 16, METHOD_UNUSED),
        ],
    }
}

#[test]
fn packages_share_selector_addresses_and_keep_local_adapters() {
    let image = link_objects(
        &[package("provider", true), package("consumer", false)],
        &plan(),
    )
    .unwrap();
    let text = &image.sections[0];
    let rodata = &image.sections[1];
    let word =
        |data: &[u8], offset| u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    let short = image.symbols[METHOD_M];
    let long = image.symbols[METHOD_ME];
    let unused = image.symbols[METHOD_UNUSED];
    assert_eq!(short + 4, long);
    assert_eq!(long + 4, unused);
    assert_eq!(word(&text.data, 8), long);
    assert_eq!(word(&text.data, 32), long);
    assert_eq!(word(&text.data, 12), rodata.load_address);
    assert_eq!(word(&text.data, 36), rodata.load_address + 20);
    assert_eq!(word(&rodata.data, 4), short);
    assert_eq!(word(&rodata.data, 24), short);
    assert_eq!(word(&rodata.data, 8), text.load_address);
    assert_eq!(word(&rodata.data, 28), text.load_address + 24);
    assert!(!image.symbols.contains_key(TABLE));
    assert!(!image.symbols.contains_key(ADAPTER_M));
    assert!(!image.symbols.contains_key("__ond_stack_top"));
}

#[test]
fn invalid_interface_metadata_errors() {
    type MalformedTable = (fn(&mut Object), &'static str);
    let edits: [MalformedTable; 10] = [
        (|o| o.sections[1].data[0] = 3, "table count"),
        (|o| o.sections[1].alignment = 2, "table section"),
        (|o| o.relocations[2].target = METHOD_M.into(), "table entry"),
        (
            |o| o.relocations[0].target = METHOD_ME.into(),
            "table entry",
        ),
        (|o| o.relocations[0].addend = 4, "table entry"),
        (
            |o| o.relocations[1].target = ADAPTER_ME.into(),
            "table entry",
        ),
        (|o| o.symbols[0].kind = SymbolKind::Object, "adapter symbol"),
        (|o| o.symbols[2].binding = Exported, "table symbol"),
        (|o| o.relocations[1].target = "heap".into(), "table entry"),
        (|o| o.relocations[1].offset = 0, "table extent"),
    ];
    for (edit, expected) in edits {
        let mut object = package("provider", true);
        edit(&mut object);
        assert!(
            link_objects(&[object], &plan())
                .unwrap_err()
                .message
                .contains(expected)
        );
    }
    let mut reserved = plan();
    reserved.heap_base_symbol = METHOD_M.into();
    assert!(
        link_objects(&[package("provider", true)], &reserved)
            .unwrap_err()
            .message
            .contains("reserved interface")
    );
}
