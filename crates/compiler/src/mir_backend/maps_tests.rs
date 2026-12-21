use super::tests::{Fixture, execute_steps, run};

#[test]
fn map_literal_evaluation_allocates_fresh_maps_and_writes_in_source_order() {
    run(
        r#"
type Table map[u32]map[string]*u32
var number: u32 = 8
var saved = Table{1: map[string]*u32{"x": &number},}
var order: u32
func mark(digit: u32, result: u32) -> u32 {
    order = order * 10 + digit
    return result
}
func empty() -> map[u32]u32 { return map[u32]u32{} }
func calc() -> u32 {
    var nilMap: map[u32]u32
    if nilMap != nil { return 1 }
    var first = empty()
    var second = empty()
    if first == nil || second == nil { return 2 }
    first[0] = 9
    if len(second) != 0 || first[0] != 9 { return 3 }
    var map = map[u32]u32{mark(1, 0): mark(2, 7), mark(3, 0): mark(4, 42),}
    if order != 1234 || len(map) != 1 || len(saved) != 1 || *saved[1]["x"] != 8 { return 4 }
    var flag = false
    var keyed = map[[1]bool]u32{[1]bool{true}: 7, [1]bool{true || flag}: map[0]}
    return keyed[[1]bool{true}]
}"#,
        "calc()",
        42,
    );
}

#[test]
fn map_literal_roots_survive_collection_during_entry_evaluation() {
    let fixture = Fixture::new(
        r#"
package main
func allocate() -> *u32 {
    for i := 0; i < 60; i++ { _ = make([]u8, 4000) }
    var n: u32 = 22
    return &n
}
func main() {
    var first: u32 = 20
    var key: u32 = 2
    var m = map[*u32]*u32{nil: &first, &key: allocate()}
    unsafe { *(4294934608 as raw *u32) = *m[nil] + *m[&key] }
}"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 6_000_000), 42);
}

#[test]
fn collection_iteration_reads_live_elements_and_holds_the_original_target() {
    run(
        r#"
func calc() -> u32 {
    var a = [3]u32{1, 2, 3}
    var sum:u32
    for elem, i in a {
        if i == 0 { a = [3]u32{9, 10, 11}; continue }
        elem += 1
        sum += elem
    }
    if sum != 23 || a[1] != 10 { return 1 }
    var s = []u32{1, 2}
    var alias = s
    for elem, i in s {
        sum += elem
        if i == 0 { s = []u32{99}; alias[1] = 18 }
    }
    if len(s) != 1 { return 2 }
    return sum
}"#,
        "calc()",
        42,
    );
}

#[test]
fn collection_iteration_evaluates_an_array_place_once_and_refreshes_bindings() {
    run(
        r#"
func calc() -> u32 {
    var a = [2]u32{10, 0}
    var b = [2]u32{99, 99}
    var p = &a
    var saved:*u32
    for item, index in *p {
        if index == 0 {
            saved = &item
            p = &b
            a[1] = 32
            continue
        }
        if p[0] != 99 || saved == &item { return 1 }
        return *saved + item
    }
    return 2
}"#,
        "calc()",
        42,
    );
}

#[test]
fn collection_iteration_reads_map_entries_without_relooking_up_keys() {
    run(
        r#"
type Key struct { Number:u32 }
type Value struct { Number:u32 }
func calc() -> u32 {
    var empty:map[Key]Value
    for _ in empty { return 1 }
    var m = make(map[Key]Value)
    m[Key{Number:1}] = Value{Number:10}
    m[Key{Number:2}] = Value{Number:20}
    var alias = m
    var sum:u32
    for key, value in m {
        sum += key.Number + value.Number
        if len(m) == 2 {
            alias[Key{Number:3 - key.Number}] = Value{Number:39 - value.Number}
            m = make(map[Key]Value)
        }
    }
    return sum
}"#,
        "calc()",
        42,
    );
}

#[test]
fn collection_iteration_preserves_managed_entries_across_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Cell struct { Number:u32 }
func main() {
    var m = make(map[u32]*Cell)
    var i:u32
    for ; i < 24; i++ {
        m[i] = &Cell{Number:i + 1}
    }
    var sum:u32
    for key, cell in m {
        _ = make([]u8, 4000)
        if cell.Number != key + 1 { return }
        sum += cell.Number
    }
    if sum == 300 {
        unsafe { *(4294934608 as raw *u32) = 42 }
    }
}"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 6_000_000), 42);
}

#[test]
fn maps_copy_handles_and_values_and_track_presence() {
    run(
        r#"
type Payload struct { Count:u32 }
type Index map[Key]Payload
type Key u32
func calc() -> u32 {
    var m:Index
    var item, there = m[1]
    if there || item.Count != 0 || len(m) != 0 || m != nil { return 1 }
    delete(m, 2)
    m = make(Index, 5)
    if nil == m { return 2 }
    m[1] = Payload{Count:42}
    var n = m
    item, there = n[1]
    if !there || item.Count != 42 || len(m) != 1 { return 3 }
    item.Count = 10
    n[2] = item
    item, there = m[2]
    if !there || item.Count != 10 || len(m) != 2 { return 4 }
    n[2] = Payload{Count:0}
    item, there = m[2]
    if !there || item.Count != 0 || len(m) != 2 { return 5 }
    delete(n, 2)
    item, there = m[2]
    if there || item.Count != 0 || len(m) != 1 { return 6 }
    return m[1].Count
}"#,
        "calc()",
        42,
    );
}

#[test]
fn maps_float_keys_normalize_zero_and_never_match_nan() {
    for ty in ["f32", "f64"] {
        run(
            &format!(
                r#"
func calc() -> u32 {{
    var m = make(map[{ty}]u32)
    var z:{ty}
    m[z] = 11
    if m[-z] != 11 {{ return 1 }}
    m[-z] = 42
    var nan = z / z
    m[nan] = 1
    m[nan] = 2
    delete(m, nan)
    if len(m) != 3 || m[nan] != 0 {{ return 2 }}
    return m[z]
}}"#
            ),
            "calc()",
            42,
        );
    }
}

#[test]
fn maps_string_keys_compare_bytes_independent_of_backing() {
    run(
        r#"
func calc() -> u32 {
    var m = make(map[string]u32, 90)
    var input = "Z" + "ab"
    m[input[1:3]] = 42
    if m["ba"] != 0 || m["a"] != 0 { return 1 }
    return m["ab"]
}"#,
        "calc()",
        42,
    );
}

#[test]
fn maps_trace_interior_keys_and_value_references_through_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Data struct { Cells:[2]u32; Pad:[24]u32 }
type Payload struct { Cell:*u32; Text:string }
var Saved:map[*u32]Payload
func hold(key:*u32) {
    var bytes = []u8{42}
    var text = "@" + (bytes as string)
    var data = &Data{Cells:[2]u32{20, 22}}
    Saved[key] = Payload{Cell:&data.Cells[1], Text:text}
    Saved[nil] = Payload{Cell:&data.Cells[0]}
    var i:u32
    for i < 80 {
        var p = &[1]u32{0}
        Saved[&p[0]] = Payload{}
        delete(Saved, &p[0])
        _ = make([]u8, 500)
        i += 1
    }
}
func main() {
    Saved = make(map[*u32]Payload)
    var key = &[2]u32{11, 22}
    hold(&key[1])
    var value, present = Saved[&key[1]]
    if !present || Saved[&key[0]].Cell != nil || len(Saved) != 2 || value.Text != "@*" { return }
    var nilValue = Saved[nil]
    unsafe { *(4294934608 as raw *u32) = *value.Cell + *nilValue.Cell }
}"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 6_000_000), 42);
}

#[test]
fn maps_evaluate_hint_and_write_operands_once_in_source_order() {
    use kagura::Bus;

    let fixture = Fixture::new(
        r#"
package main
const Missing:map[u32]u32 = nil
var Trace:u32
func hint() -> u32 {
    Trace = Trace * 10 + 4
    return 64
}
func receiver() -> map[u32]u32 {
    Trace = Trace * 10 + 1
    return Missing
}
func key() -> u32 {
    Trace = Trace * 10 + 2
    return 7
}
func value() -> u32 {
    Trace = Trace * 10 + 3
    unsafe { *(4294934608 as raw *u32) = Trace }
    return 1
}
func main() {
    _ = make(map[u32]u32, hint())
    receiver()[key()] = value()
    unsafe { *(4294934608 as raw *u32) = 0 }
}"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = super::tests::machine(&image);
    for _ in 0..100_000 {
        if cpu.step(&mut bus).is_err() {
            assert_eq!(bus.read32(0xffff8050).unwrap(), 4123);
            return;
        }
    }
    panic!("nil map assignment did not trap");
}

#[test]
fn maps_cross_package_boundary_with_recursive_value_type() {
    let fixture = Fixture::new(
        r#"
package main
import "test/table"
func main() {
    var data = table.New()
    var nested = table.New()
    nested[12] = nested
    table.Put(data, nested)
    found, ok := data[5]
    if !ok || found[12] == nil { return }
    if table.Value(found) != 42 { return }
    unsafe { *(4294934608 as raw *u32) = 42 }
}"#,
    );
    std::fs::create_dir(fixture.0.join("table")).unwrap();
    std::fs::write(
        fixture.0.join("table/table.ond"),
        r#"
package table
type Entries map[u32]Entries
func New() -> Entries { return make(Entries) }
func Put(m:Entries, v:Entries) { m[5] = v }
func Value(m:Entries) -> u32 {
    if m[12] != nil { return 42 }
    return 0
}"#,
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 200_000), 42);
}

#[test]
fn maps_reject_ineligible_keys_and_place_or_tuple_use() {
    for (declarations, body, expected) in [
        ("", "_ = make(map[[]u32]u32)", "map key requires"),
        ("", "_ = make(map[func()]u32)", "map key requires"),
        ("", "_ = make(map[raw *u32]u32)", "map key requires"),
        ("", "_ = make(map[[0][]u32]u32)", "map key requires"),
        (
            "type Key struct { value: [2]func() }",
            "_ = make(map[Key]u32)",
            "map key requires",
        ),
        ("", "var m = make(map[u32]u32); _ = &m[0]", "addressable"),
        ("", "var m = make(map[u32]u32); m[0]++", "plain assignment"),
        (
            "",
            "var m = make(map[u32]u32); _ = m == m",
            "only be compared to nil",
        ),
        (
            "func take(_:u32, _:bool) {}",
            "var m = make(map[u32]u32); take(m[0])",
            "argument",
        ),
    ] {
        let fixture = Fixture::new(&format!(
            "package main\n{declarations}\nfunc main() {{ {body} }}"
        ));
        let result = ond_compiler_core::compile_project(&fixture.0)
            .err()
            .unwrap();
        assert!(
            result
                .diagnostics()
                .iter()
                .any(|d| d.message.contains(expected)),
            "{body}: {result:?}",
        );
    }
}
