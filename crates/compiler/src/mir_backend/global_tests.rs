//! Real CPU tests for zero storage, static relocations and MIR-ordered startup.
use super::{
    tests::{Fixture, execute, run},
    *,
};
use std::fs;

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
