use super::tests::{Fixture, execute, execute_steps, machine, run};
use kagura::Bus;

#[test]
fn slice_values_share_storage_and_growth_retains_original_references() {
    run(
        r#"
var saved: []u32 = []u32{}
func initial() -> []u32 { return []u32{4, 5, 6} }
func calc() -> u32 {
    var empty: []u32
    var nilPointer: *[]u32 = nil
    if len(empty) != 0 || cap(saved) != 0 || nilPointer != nil { return 0 }
    var original = initial()
    var separate = initial()
    var part = original[1:3]
    var pointer = &part
    if len(part) != 2 || cap(part) != 2 { return 1 }
    (*pointer)[0] += 2
    var cell = &original[1]
    if cell != &part[0] || separate[1] != 5 { return 2 }
    part = append(part, 11, 12)
    if len(part) != 4 || cap(part) < len(part) || part[2] != 11 { return 3 }
    part[0] = 35
    if cell == &part[0] { return 4 }
    return *cell + part[0]
}"#,
        "calc()",
        42,
    );
}

#[test]
fn slice_spread_overlaps_and_assignment_captures_destination() {
    run(
        r#"
var global: []u32
func replace() -> u32 { global = []u32{27}; return 19 }
func calc() -> u32 {
    var spare = make([]u32, 0, 6)
    var full = append(spare, 1, 2, 3, 4)
    var dst = append(spare, 99)
    dst = append(dst, full[0:3]...)
    if dst[0] != 99 || dst[1] != 99 || dst[2] != 2 || dst[3] != 3 { return 0 }
    var copy = make([]u32, 2, 3)
    if len(copy) != 2 || cap(copy) != 3 || copy[1] != 0 { return 1 }
    global = copy
    global[1] = replace()
    if copy[1] != 19 || global[0] != 27 { return 2 }
    var bytes = []u8{21, 0}
    bytes = append(bytes, bytes[0:1]...)
    return (bytes[0] as u32) + (bytes[2] as u32)
}"#,
        "calc()",
        42,
    );
}

#[test]
fn slice_abi_passes_four_words_as_a_unit_across_packages() {
    let fixture = Fixture::new(
        r#"
package main
import "test/lib"
func main() {
    var a = lib.Direct([]u32{30, 4}, 8)
    var b, ok = lib.Indirect(1, 2, 3, a, 4)
    var pointer = lib.Capture(b)
    var answer:u32
    if ok { answer = (*pointer)[0] }
    unsafe { *(4294934608 as raw *u32) = answer }
}
"#,
    );
    std::fs::create_dir(fixture.0.join("lib")).unwrap();
    std::fs::write(
        fixture.0.join("lib/source.ond"),
        r#"
package lib
func Direct(values:[]u32, extra:u32) -> []u32 {
    values[1] += extra
    return values
}
func Indirect(a:u32, b:u32, c:u32, values:[]u32, d:u32) -> ([]u32, bool) {
    if a + b + c + d != 10 { return []u32{}, false }
    return []u32{values[0] + values[1]}, true
}
func Capture(values:[]u32) -> *[]u32 { return &values }
"#,
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn slice_fields_and_array_cells_preserve_all_descriptor_words() {
    run(
        r#"
type Box struct { Items: []u32 }
func produce() -> []u32 {
    var box: Box
    box.Items = []u32{2, 10, 30}[1:3]
    return box.Items
}
func calc() -> u32 {
    var data: [2][]u32
    data[1] = produce()
    var snapshot = data
    data[1] = []u32{}
    var value = snapshot[1]
    if len(value) != 2 || cap(value) != 2 { return 0 }
    return value[0] + value[1] + 2
}"#,
        "calc()",
        42,
    );
}

#[test]
fn slice_safepoints_trace_nested_backing_and_cells_outside_the_view() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { value:u32 }
type Wrapped struct { storage: [][]*Node }
var root: Wrapped
func prepare() {
    var short = make([][]*Node, 1, 2)
    var long = append(short, []*Node{&Node{value:41}})
    long[0] = []*Node{&Node{value:1}}
    root.storage = long
}
func main() {
    prepare()
    var short = root.storage[0:1]
    var live = &root.storage[1]
    root.storage = [][]*Node{}
    var i:u32
    for i < 800 {
        _ = make([]u32, 40)
        i += 1
    }
    var answer = (*live)[0].value + short[0][0].value
    unsafe { *(4294934608 as raw *u32) = answer }
}
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 2_800_000), 42);
}

#[test]
fn named_slice_compound_index_evaluates_base_and_index_once() {
    run(
        r#"
type Buffer []u32
var state: Buffer
var evaluations:u32
func receiver() -> *Buffer { evaluations += 1; return &state }
func index() -> u32 { evaluations += 1; return 0 }
func calc() -> u32 {
    state = []u32{20} as Buffer
    (*receiver())[index()] += 20
    if evaluations != 2 { return 0 }
    return state[0] + evaluations
}"#,
        "calc()",
        42,
    );
}

#[test]
fn slice_growth_and_interior_roots_survive_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { value:u32; children:[]Node }
var roots: [][]*Node
func original(value:u32) -> []*Node { return []*Node{&Node{value:value}} }
func grow() -> []*Node {
    var left = original(19)
    var right = original(23)
    _ = make([]u32, 100)
    return append(left, right...)
}
func main() {
    var grown = grow()
    roots = [][]*Node{grown}
    var cell = &grown[0]
    grown = append(grown, &Node{value:8})
    roots[0] = []*Node{}
    var i:u32
    for i < 60 {
        _ = make([]u32, 40)
        i += 1
    }
    var value = (*cell).value + grown[1].value
    unsafe { *(4294934608 as raw *u32) = value }
}
"#,
    );
    let first = crate::test_support::compile_image(&fixture.0).unwrap();
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack=8192\nram={}\n",
            first.heap_base - 0x1000 + 512 + 8192
        ),
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, 512);
    assert_eq!(execute_steps(&image, 1_500_000), 42);
}

#[test]
fn dynamic_slice_failures_trap() {
    for source in [
        "func fail(n:u32) { _ = make([]u64, 0, n) }; func main() { fail(536870912) }",
        "func fail(n:u32) { _ = make([]u32, n, 2) }; func main() { fail(3) }",
        "func fail(n:u32) { var s = []u8{1}; _ = s[0:n] }; func main() { fail(2) }",
        "type Empty struct {}; func fail(n:u32) { var z = make([]Empty, n); _ = append(z, Empty{}) }; func main() { fail(4294967295) }",
    ] {
        let fixture = Fixture::new(&format!("package main\n{source}"));
        let image = crate::test_support::compile_image(&fixture.0).unwrap();
        let (mut cpu, mut bus, _) = machine(&image);
        let trap = (0..10_000).find_map(|_| cpu.step(&mut bus).err());
        assert_eq!(
            trap.map(|error| error.code()),
            Some(kagura::FaultCode::InvalidInstruction),
            "{source}"
        );
    }
}

#[test]
fn slice_assignment_traps_after_rhs_side_effects() {
    let fixture = Fixture::new(
        r#"
package main
func effect() -> u32 {
    unsafe { *(4294934608 as raw *u32) = 42 }
    return 99
}
func main() {
    var empty: []u32
    empty[0] = effect()
}
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = machine(&image);
    for _ in 0..10_000 {
        if let Err(fault) = cpu.step(&mut bus) {
            assert_eq!(fault.code(), kagura::FaultCode::InvalidInstruction);
            assert_eq!(bus.read32(4294934608).unwrap(), 42);
            return;
        }
    }
    panic!("expected slice bounds fault");
}

#[test]
fn append_in_place_preserves_alias_and_exact_fit() {
    use ond_protocol::debug::DebugOperation;
    let fixture = Fixture::new(
        r#"package main
func calc() -> u32 {
    s := make([]u32, 1, 2)
    a := append(s, 20)
    b := append(s, 21)
    if len(s) != 1 || len(b) != 2 || cap(b) != 2 { return 0 }
    return a[1] + b[1]
}
func main() { unsafe { *(4294934608 as raw *u32) = calc() } }
"#,
    );
    let compiled = crate::pipeline::compile_project(&fixture.0).unwrap();
    for line in [4, 5] {
        let ranges: Vec<_> = compiled
            .debug_objects
            .iter()
            .flat_map(|o| &o.ranges)
            .filter(|r| {
                r.source
                    .as_ref()
                    .is_some_and(|s| s.line == line && s.column == 10)
            })
            .map(|r| r.operation)
            .collect();
        assert!(ranges.contains(&DebugOperation::MemoryRead));
        assert!(ranges.contains(&DebugOperation::MemoryWrite));
        assert!(!ranges.contains(&DebugOperation::Call));
        assert!(!ranges.contains(&DebugOperation::ExplicitTrap));
    }
    assert_eq!(
        execute(&crate::test_support::build_compilation(&compiled).unwrap()),
        42
    );
}

#[test]
fn append_in_place_requires_proven_header_and_single_u32() {
    for body in [
        "s := make([]u32, 1, 1); _ = append(s, 1)",
        "s := make([]u32, 0, n); _ = append(s, 1)",
        "s := make([]u32, 0, 2); s = make([]u32, 0); _ = append(s, 1)",
        "s := make([]u32, 0, 2); p := &s; *p = make([]u32, 0); _ = append(s, 1)",
        "s := make([]u32, 0, 2); if n == 0 { s = make([]u32, 0) }; _ = append(s, 1)",
        "s := make([]u32, 0, 2); _ = append(s, 1, 2)",
        "s := make([]u32, 0, 2); _ = append(s, s...)",
        "s := make([]buffer, 0, 2); var b:buffer; _ = append(s, b)",
    ] {
        let fixture = Fixture::new(&format!(
            "package main\nfunc test(n:u32) {{ _ = n; {body} }}\nfunc main() {{ test(0) }}\n"
        ));
        let compiled = crate::pipeline::compile_project(&fixture.0).unwrap();
        assert!(
            compiled
                .debug_objects
                .iter()
                .flat_map(|o| &o.ranges)
                .any(|r| r.message.as_deref() == Some("slice capacity overflow")),
            "{body}"
        );
        execute(&crate::test_support::build_compilation(&compiled).unwrap());
    }
}
