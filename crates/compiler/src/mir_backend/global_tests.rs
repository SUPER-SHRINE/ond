//! Real CPU tests for zero storage, static relocations and MIR-ordered startup.
use super::{
    tests::{Fixture, execute, run},
    *,
};
use std::fs;

#[test]
fn dense_package_array_initialization_fits_the_startup_stack() {
    let values = (1..=2048)
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(",");
    run(
        &format!("var Pointer = &Data[17]\nvar Data = [2048]u32{{{values}}}"),
        "*Pointer + Data[2047]",
        2066,
    );
}

#[test]
fn package_initializer_constant_stores_keep_the_base_across_wide_far_offsets() {
    let fixture = Fixture::new(
        r#"package main
var Data = &[4100]u64{4095: 4294967297, 4096: 8589934594, 4097: 12884901891}
func result() -> u32 {
    if Data[4095] != 4294967297 || Data[4096] != 8589934594 || Data[4097] != 12884901891 { return 0 }
    return 42
}
func main() { unsafe { *(4294934608 as raw *u32) = result() } }
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(super::tests::execute_steps(&image, 2_000_000), 42);
}

#[test]
fn package_initializers_use_heap_and_existing_global_storage() {
    use kagura::Bus;

    let fixture = Fixture::new(
        r#"package main
type Empty struct {}
type Bundle struct { Items: []*[2]u32; Table: map[u32]u32 }
const N: u32 = 2
var Ref = &Large[4095]
var Root = &Bundle{Items: []*[2]u32{&[2]u32{7, 13}, &[2]u32{7, 13}}, Table: make(map[u32]u32, N)}
var ZeroA, ZeroB = &Empty{}, &Empty{}
var Slice = make([]u32, N, N + 2)
var Large = [4096]u32{4095: 19}
func main() {
    Root.Table[7] = Root.Items[0][1]
    Slice[0] = 3
    if Root.Items[0] == Root.Items[1] || ZeroA == nil || ZeroB == nil || ZeroA == ZeroB { return }
    unsafe { *(4294934608 as raw *u32) = *Ref + Root.Table[7] + Slice[0] + len(Slice) + cap(Slice) }
}
"#,
    );
    let compilation = crate::compile_project(&fixture.0).unwrap();
    let obj = compilation
        .objects
        .iter()
        .find(|object| object.name == ".")
        .unwrap();
    for name in [
        "main.Ref",
        "main.Root",
        "main.ZeroA",
        "main.ZeroB",
        "main.Slice",
        "main.Large",
    ] {
        let symbol = obj
            .symbols
            .iter()
            .find(|symbol| symbol.name == name)
            .unwrap();
        assert_eq!(symbol.section, Some(SectionKind::Bss));
    }
    let image = crate::test_support::build_compilation(&compilation).unwrap();
    let (mut cpu, mut bus, _) = super::tests::machine(&image);
    for _ in 0..200_000 {
        cpu.step(&mut bus).unwrap();
        if bus.read32(0xffff8040).unwrap() != 0xdeadbeef {
            assert_eq!(bus.read32(0xffff8040).unwrap(), 0);
            assert_eq!(bus.read32(0xffff8050).unwrap(), 41);
            let read =
                |bus: &mut kagura::DefaultBus, symbol| bus.read32(image.symbols[symbol]).unwrap();
            assert_eq!(read(&mut bus, "main.Ref"), image.symbols["main.Large"]);
            assert_eq!(bus.read32(image.symbols["main.Ref"] + 4).unwrap(), 4095 * 4);
            for symbol in ["main.Root", "main.ZeroA", "main.ZeroB", "main.Slice"] {
                assert!(
                    (image.heap_base..image.stack_bottom).contains(&read(&mut bus, symbol)),
                    "{symbol}"
                );
            }
            return;
        }
    }
    panic!("initialization never reached normal exit");
}

#[test]
fn package_initializer_keeps_pending_and_global_references_alive_across_collection() {
    let fixture = Fixture::new(
        r#"package main
type Pair struct { First: *[2]u32; Second: []u32 }
var First = &[2]u32{19, 23}
var _ = make([]u32, 8000)
var Next = Pair{First: &[2]u32{11, 12}, Second: make([]u32, 8000)}
func value() -> u32 {
    Next.Second = []u32{}
    for i := 0 as u32; i < 4; i += 1 {
        _ = make([]u32, 8000)
    }
    return First[0] + Next.First[1]
}
func main() { unsafe { *(4294934608 as raw *u32) = value() } }
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(super::tests::execute_steps(&image, 2_000_000), 31);
}

#[test]
fn package_initializer_allocation_fault_stops_before_later_values_and_main() {
    use kagura::{Bus, FaultCode};

    let fixture = Fixture::new(
        r#"package main
var Before: u32 = 17
var _ = &[65536]u32{}
var After: u32 = 41
func main() { unsafe { *(4294934608 as raw *u32) = 42 } }
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = super::tests::machine(&image);
    for _ in 0..200_000 {
        if let Err(fault) = cpu.step(&mut bus) {
            assert_eq!(fault.code(), FaultCode::InvalidInstruction);
            assert_eq!(bus.read32(image.symbols["main.Before"]).unwrap(), 17);
            assert_eq!(bus.read32(image.symbols["main.After"]).unwrap(), 0);
            assert_eq!(bus.read32(0xffff8050).unwrap(), 0);
            assert_eq!(bus.read32(0xffff8040).unwrap(), 0xdeadbeef);
            return;
        }
    }
    panic!("oversized discarded referent did not trap");
}

#[test]
fn here_reports_own_and_external_package_paths_without_changing_debug_paths() {
    let fixture = Fixture::new(
        "package main\nimport own \"test/shared\"\nimport external \"shared\"\nfunc main(){if own.File()==\"test/shared/shared.ond [2]\" && external.File()==\"shared/lib.ond [2]\"{unsafe{*(4294934608 as raw *u32)=1}}}",
    );
    fs::create_dir(fixture.0.join("shared")).unwrap();
    fs::write(
        fixture.0.join("shared/shared.ond"),
        "package shared\nfunc File()->string{return here()}",
    )
    .unwrap();
    let external = ond_compiler_core::ExternalSources::from([(
        "shared/lib.ond".to_string(),
        ond_compiler_core::ExternalSource {
            path: fixture.0.join("vendor/shared/physical.ond"),
            text: "package shared\nfunc File()->string{return here()}".to_string(),
        },
    )]);
    let loaded = ond_compiler_core::load_project_with_inputs(
        &fixture.0,
        &Default::default(),
        &[],
        &Default::default(),
        &external,
    )
    .unwrap();
    let compilation = crate::pipeline::compile_loaded_project(loaded).unwrap();
    let image = crate::test_support::build_compilation(&compilation).unwrap();
    assert_eq!(execute(&image), 1);
    for (package, path, debug_path) in [
        (
            "test/shared",
            b"test/shared/shared.ond".as_slice(),
            "shared/shared.ond",
        ),
        ("shared", b"shared/lib.ond".as_slice(), "shared/lib.ond"),
    ] {
        let object = compilation
            .objects
            .iter()
            .find(|object| object.name == package)
            .unwrap();
        let rodata = object
            .sections
            .iter()
            .find(|section| section.kind == SectionKind::Rodata)
            .unwrap();
        assert!(rodata.data.windows(path.len()).any(|bytes| bytes == path));
        let debug = compilation
            .debug_objects
            .iter()
            .find(|debug| debug.package == package)
            .unwrap();
        assert!(debug.functions.iter().any(|function| {
            function
                .source
                .as_ref()
                .is_some_and(|source| source.path == debug_path)
        }));
    }
}

#[test]
fn global_objects_use_checked_natural_bss_layout_and_abs32_relocations() {
    let f = Fixture::new(
        "package main\nvar A:u8=1\nvar B:u16=2\nvar C:u8=3\nvar Z:struct{}\nfunc main(){B=9}",
    );
    let p = f.core();
    let objects = codegen_objects(&p).unwrap();
    let o = &objects[0];
    let bss = o
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Bss)
        .unwrap();
    assert!(bss.data.is_empty());
    // 公開契約: globalは自然alignmentのBssで、非zeroの領域同士は重ならない。
    let mut regions = Vec::new();
    for (name, size, alignment) in [
        ("main.A", 1, 1),
        ("main.B", 2, 2),
        ("main.C", 1, 1),
        ("main.Z", 0, 1),
    ] {
        let symbol = o.symbols.iter().find(|s| s.name == name).unwrap();
        assert_eq!(symbol.section, Some(SectionKind::Bss), "{name}");
        assert_eq!(symbol.offset % alignment, 0, "{name}");
        assert_eq!(symbol.size, size, "{name}");
        let end = symbol.offset.checked_add(size).unwrap();
        assert!(end <= bss.memory_size);
        if size > 0 {
            for &(start, prior_end) in &regions {
                assert!(end <= start || symbol.offset >= prior_end);
            }
            regions.push((symbol.offset, end));
        }
    }
    assert!(
        o.relocations
            .iter()
            .any(|r| r.kind == RelocationKind::Abs32 && r.target == "main.B")
    );
}

#[test]
fn aggregate_constants_keep_stable_rodata_addresses() {
    run(
        "const Data=[3]u16{10,20,30}\nfunc data()->*[3]u16{return &Data}\nfunc calc()->u32{var p=data();return Data[1] as u32+p[2] as u32}",
        "calc()",
        50,
    );
}

#[test]
fn here_uses_one_based_lexical_lines_and_a_shared_path_literal() {
    run(
        "func locate()->string{\nreturn here()\n}\nfunc calc()->u32{if locate()==\"test/main.ond [3]\" {return 1};return 0}",
        "calc()",
        1,
    );

    let fixture = Fixture::new(
        "package main\nfunc first()->string{return here()}\nfunc second()->string{return here()}\nfunc main(){_ = first; _ = second }",
    );
    let objects = codegen_objects(&fixture.core()).unwrap();
    let object = objects.iter().find(|object| object.name == ".").unwrap();
    let paths = object
        .symbols
        .iter()
        .filter(|symbol| {
            symbol.name.starts_with("\u{1}ond.string.")
                && symbol.size == b"test/main.ond".len() as u32
        })
        .count();
    assert_eq!(paths, 1);
}

#[test]
fn string_literals_store_exact_bytes_and_share_equal_payloads() {
    let fixture = Fixture::new(
        "package main\nfunc first()->string{return \"foobar\"}\nfunc short()->string{return \"bar\"}\nfunc same()->string{return \"foobar\"}\nfunc main(){_ = first; _ = short; _ = same }",
    );
    let objects = codegen_objects(&fixture.core()).unwrap();
    let object = objects.iter().find(|object| object.name == ".").unwrap();
    let rodata = object
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Rodata)
        .unwrap();
    let mut payloads = object
        .symbols
        .iter()
        .filter(|symbol| symbol.name.starts_with("\u{1}ond.string."))
        .map(|symbol| {
            assert_eq!(symbol.section, Some(SectionKind::Rodata));
            let begin = symbol.offset as usize;
            &rodata.data[begin..begin + symbol.size as usize]
        })
        .collect::<Vec<_>>();
    payloads.sort_unstable();
    assert_eq!(payloads, [b"bar".as_slice(), b"foobar".as_slice()]);
    assert_eq!(&rodata.data[..9], b"barfoobar");
}

#[test]
fn exported_aggregate_constant_address_links_across_packages() {
    let fixture = Fixture::new(
        "package main\nimport \"test/shared\"\nfunc main(){ unsafe { var p=&shared.Data;*(4294934608 as raw *u32) = p[0] as u32+p[1] as u32 } }",
    );
    fs::create_dir(fixture.0.join("shared")).unwrap();
    fs::write(
        fixture.0.join("shared/shared.ond"),
        "package shared\nconst Data=[2]u8{20,22}",
    )
    .unwrap();
    assert_eq!(
        execute(&crate::test_support::compile_image(&fixture.0).unwrap()),
        42
    );
}

#[test]
fn direct_writes_to_static_constants_and_string_literals_are_rejected() {
    for statement in ["Data[0]=9", "\"abc\"[0]=9"] {
        let fixture = Fixture::new(&format!(
            "package main\nconst Data=[1]u8{{1}}\nfunc main(){{{statement}}}"
        ));
        let error = crate::pipeline::compile_project(&fixture.0).unwrap_err();
        assert!(error.to_string().contains("cannot assign to a constant"));
    }
}

#[test]
fn global_capacity_overflow_is_an_error_not_a_large_host_allocation() {
    for (declaration, expected) in [
        ("var A:[65536]u8", "does not fit"),
        ("var A:[4294967295]u8", "overflow"),
        ("var A:[2147483648]u8\nvar B:[2147483648]u8", "overflow"),
    ] {
        let f = Fixture::new(&format!("package main\n{declaration}\nfunc main(){{}}"));
        let err = crate::test_support::compile_image(&f.0).unwrap_err();
        assert!(err.to_string().contains(expected), "{err}");
    }
}

#[test]
fn combined_package_bss_overflow_is_diagnosed_by_linker() {
    let f = Fixture::new(
        "package main\nimport \"test/other\"\nvar A:[2147483648]u8\nfunc main(){ _ = &other.B }",
    );
    fs::create_dir(f.0.join("other")).unwrap();
    fs::write(
        f.0.join("other/other.ond"),
        "package other\nvar B:[2147483648]u8",
    )
    .unwrap();
    let err = crate::test_support::compile_image(&f.0).unwrap_err();
    assert!(
        err.to_string().contains("linked section size overflow"),
        "{err}"
    );
}
