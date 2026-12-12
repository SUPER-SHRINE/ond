use super::tests::{Fixture, execute_steps, run};

#[test]
fn managed_array_access_and_interior_identity() {
    run(
        r#"
func calc() -> u32 {
    var p = &[3]u32{1, 2, 3}
    var i: u32 = 1
    var element = &p[i]
    p[i] = 40
    *element += 2
    if element != &(*p)[i] || element == &p[0] || element == nil { return 0 }
    return p[i]
}"#,
        "calc()",
        42,
    );
}

#[test]
fn collector_reclaims_cycles_and_preserves_interior_and_global_roots() {
    let file = Fixture::new(
        r#"
package main
type Node struct { value:u32; edge:*Node; pad:[32]u32 }
var Global: [1]*Node
func create(value:u32) -> *Node {
    var p = &Node{value:value}
    p.edge = p
    return p
}
func fill(n:u32) {
    var i:u32
    for i < n {
        create(i)
        i += 1
    }
}
func preserve() -> u32 {
    var p = create(19)
    var interior = &p.value
    p = nil
    var callback:func(u32) = fill
    callback(480)
    return *interior + Global[0].edge.value
}

func main() {
    Global[0] = create(23)
    var value = preserve()
    unsafe { *(4294934608 as raw *u32) = value }
}
"#,
    );
    let image = crate::test_support::compile_image(&file.0).unwrap();
    assert_eq!(execute_steps(&image, 2_000_000), 42);
}

#[test]
fn escaping_loop_declarations_have_distinct_storage() {
    run(
        r#"
func calc() -> u32 {
    var destinations:[2]*u32
    var i:u32
    for i < 2 {
        var x:u32 = 20 + i
        destinations[i] = &x
        i += 1
    }
    if destinations[0] == destinations[1] { return 0 }
    return *destinations[0] + *destinations[1] + 1
}"#,
        "calc()",
        42,
    );
}

#[test]
fn cached_escape_summary_controls_cross_package_stack_borrows() {
    use crate::mir_backend::{codegen_artifacts, runtime::Helper};
    use std::collections::{BTreeMap, BTreeSet};

    let fixture =
        Fixture::new("package main\nimport \"test/borrow\"\nfunc main(){borrow.Get(&[1]u32{42})}");
    std::fs::create_dir(fixture.0.join("borrow")).unwrap();
    std::fs::write(
        fixture.0.join("borrow/source.ond"),
        "package borrow\nfunc Get(p:*[1]u32)->u32 { return p[0] }",
    )
    .unwrap();
    let project = fixture.core();
    let root = BTreeSet::from([String::from(".")]);
    let (_, summaries) = codegen_artifacts(&project, &root, None, &BTreeMap::new()).unwrap();
    let summary = summaries["test/borrow"].clone();
    assert_eq!(summary.noescape.values().next().unwrap(), &[0]);

    for (version, understood) in [(1, true), (2, true), (3, false)] {
        let mut incoming = summary.clone();
        incoming.version = version;
        let cached = BTreeMap::from([(String::from("test/borrow"), Some(incoming))]);
        let (output, _) = codegen_artifacts(&project, &root, None, &cached).unwrap();
        assert_eq!(
            output.objects[0]
                .relocations
                .iter()
                .any(|reloc| reloc.target == Helper::GcAlloc.symbol()),
            !understood,
        );
    }
}

#[test]
fn temporary_backing_tracks_aliases_and_both_append_origins() {
    use super::{BackingPlacement, gc};
    use std::collections::BTreeMap;

    let fixture = Fixture::new(
        r#"
package main
type Item struct { value:*u32 }
var Saved:[]u32
func use(s:[]u32) -> u32 { return s[0] }
func forward(s:[]u32) -> u32 { copied := s; return use(copied[0:1]) }
func readText(s:string) -> u8 { return s[0] }
func samples(input:[]u32, callback:func([]u32), suffix:string) -> u32 {
    before := make([]u32, 1, 2)
    alias := before[0:1]
    grown := append(alias, 12)
    localLiteral := []u32{7}
    left := suffix + "a"
    final := left + "b"
    escaping := make([]u32, 1, 2)
    escapingGrowth := append(escaping, 13)
    Saved = escapingGrowth
    throughCallback := []u32{1}
    callback(throughCallback)
    withReferences := make([]Item, 2)
    mixed := append(input, 3)
    var total:u32
    for i:=0 as u32; i<2; i+=1 {
        cyclic := []u32{5}
        total += cyclic[0] + before[0]
    }
    return total + forward(grown) + localLiteral[0] + (readText(final) as u32) +
        len(withReferences) + len(mixed)
}
func main() { _ = samples }
"#,
    );
    let project = fixture.core();
    let (known, _) = gc::escape::summarize(&project, &BTreeMap::new());
    assert_eq!(known["main.forward"], [0]);
    assert_eq!(known["main.readText"], [0]);
    let f = project.packages[0]
        .functions
        .iter()
        .find(|f| f.name == "main.samples")
        .unwrap();
    let plan = gc::backing::Plan::new(&project.types, f, &known);
    for (name, expected) in [
        ("before", BackingPlacement::Temporary),
        ("alias", BackingPlacement::Temporary),
        ("grown", BackingPlacement::Temporary),
        ("localLiteral", BackingPlacement::Temporary),
        ("left", BackingPlacement::Temporary),
        ("final", BackingPlacement::Temporary),
        ("escaping", BackingPlacement::GcHeap),
        ("escapingGrowth", BackingPlacement::GcHeap),
        ("throughCallback", BackingPlacement::GcHeap),
        ("withReferences", BackingPlacement::GcHeap),
        ("mixed", BackingPlacement::Unknown),
        ("cyclic", BackingPlacement::GcHeap),
    ] {
        let local = f
            .locals
            .iter()
            .find(|l| l.name.as_deref() == Some(name))
            .unwrap();
        assert_eq!(plan.placement(local.id), expected, "{name}");
    }
    let source = std::fs::read_to_string(fixture.0.join("main.ond")).unwrap();
    let mixed_append = f
        .blocks
        .iter()
        .flat_map(|b| &b.instructions)
        .find(|i| {
            matches!(i.kind, super::mir::InstructionKind::SliceAppend { .. })
                && source[i.span.start..i.span.end] == *"append(input, 3)"
        })
        .unwrap();
    assert!(plan.temporary.contains(&mixed_append.id));
}

#[test]
fn cached_slice_and_string_borrows_use_only_matching_summary_versions() {
    use super::gc;
    use std::collections::BTreeMap;

    let fixture = Fixture::new(
        "package main\nimport \"test/borrow\"\nfunc main() { s := []u32{42}; text := borrow.Word() + \"!\"; _ = borrow.Use(s, text) }",
    );
    std::fs::create_dir(fixture.0.join("borrow")).unwrap();
    std::fs::write(
        fixture.0.join("borrow/source.ond"),
        "package borrow\nfunc Word()->string { return \"a\" }\nfunc Use(s:[]u32, text:string)->u32 { return s[0] + (text[0] as u32) }",
    )
    .unwrap();
    let project = fixture.core();
    let (_, summaries) = gc::escape::summarize(&project, &BTreeMap::new());
    let summary = &summaries["test/borrow"];
    assert_eq!(summary.noescape["test/borrow.Use"], [0, 1]);
    let f = project.packages[0]
        .functions
        .iter()
        .find(|f| f.name == "main.main")
        .unwrap();
    for (version, expected) in [(1, 0), (2, 2), (3, 0)] {
        let mut incoming = summary.clone();
        incoming.version = version;
        let cached = BTreeMap::from([("test/borrow".into(), Some(incoming))]);
        let (known, _) = gc::escape::summarize(&project, &cached);
        let plan = gc::backing::Plan::new(&project.types, f, &known);
        assert_eq!(plan.temporary.len(), expected, "summary v{version}");
    }
}

#[test]
fn returning_releases_temporary_backing_without_a_collection() {
    use kagura::Bus;

    let fixture = Fixture::new(
        r#"
package main
func build() -> []u32 {
    temp := []u32{42}
    result := []u32{temp[0]}
    return result
}
func main() {
    result := build()
    unsafe { *(4294934608 as raw *u32) = result[0] }
}
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = super::tests::machine(&image);
    for _ in 0..20_000 {
        cpu.step(&mut bus).unwrap();
        if bus.read32(0xffff8050).unwrap() == 42 {
            let block_bytes = 16;
            assert_eq!(bus.read32(image.heap_base).unwrap(), block_bytes);
            assert_eq!(
                bus.read32(image.heap_base + block_bytes).unwrap(),
                block_bytes | 1
            );
            return;
        }
    }
    panic!("caller did not receive the managed slice");
}

#[test]
fn temporary_backing_allocation_failure_preserves_existing_owner_blocks() {
    use kagura::{Bus, FaultCode};

    let fixture = Fixture::new(
        r#"
package main
func main() {
    first := []u32{17}
    unsafe { *(4294934608 as raw *u32) = first[0] }
    second := []u32{42}
    unsafe { *(4294934608 as raw *u32) = second[0] }
}
"#,
    );
    let first = crate::test_support::compile_image(&fixture.0).unwrap();
    let block_bytes = 16;
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack=8192\nram={}\n",
            first.heap_base - 0x1000 + block_bytes + 8192
        ),
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, block_bytes);
    let (mut cpu, mut bus, _) = super::tests::machine(&image);
    for _ in 0..20_000 {
        if let Err(fault) = cpu.step(&mut bus) {
            assert_eq!(fault.code(), FaultCode::InvalidInstruction);
            assert_eq!(bus.read32(0xffff8050).unwrap(), 17);
            assert_eq!(bus.read32(image.heap_base).unwrap(), block_bytes | 1);
            return;
        }
    }
    panic!("allocation did not trap with the owning temporary block still allocated");
}

#[test]
fn temporary_backing_survives_collection_and_releases_only_its_owner() {
    let fixture = Fixture::new(
        r#"
package main
var Trace:u32
func churn() {
    for i:=0 as u32; i<6; i+=1 {
        waste := make([]u32, 32)
        waste[0] = i
    }
}
func inner(x:u32) -> u32 {
    first := make([]u32, 8)
    second := append(first, x)
    churn()
    return second[8]
}
func change(p:*u32) {
    churn()
    *p += 1
    Trace += 1
}
func outer(x:u32, suffix:string) -> (result:u32) {
    a := []u32{0, 17, 0}
    text := suffix + "x"
    defer change(&result)
    other := inner(x)
    churn()
    view := a[1:2]
    result = view[0] + other + (text[0] as u32) - 97
    return result
}
func main() {
    var actual:u32
    for i:=0 as u32; i<4; i+=1 { actual = outer(24, "a") }
    if Trace == 4 {
        unsafe { *(4294934608 as raw *u32) = actual }
    }
}
"#,
    );
    let first = crate::test_support::compile_image(&fixture.0).unwrap();
    let heap_bytes = 360;
    let stack_bytes = 8192;
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack={stack_bytes}\nram={}\n",
            first.heap_base - 0x1000 + heap_bytes + stack_bytes
        ),
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, heap_bytes);
    assert_eq!(execute_steps(&image, 2_000_000), 42);
}

#[test]
fn collection_drops_a_projected_root_before_its_replacement() {
    let fixture = Fixture::new(
        r#"
package main
type Record struct { value:u32; padding:[32]u32 }
func create(value:u32) -> *Record { return &Record{value:value} }
func main() {
    var slots:[1]*Record
    slots[0] = create(19)
    slots[0] = create(42)
    var result = slots[0].value
    unsafe { *(4294934608 as raw *u32) = result }
}
"#,
    );
    let first = crate::test_support::compile_image(&fixture.0).unwrap();
    let block_size = 4 + 32 * 4 + 8;
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack=8192\nram={}\n",
            first.heap_base - 0x1000 + block_size + 8192
        ),
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, block_size);
    assert_eq!(execute_steps(&image, 100_000), 42);
}
