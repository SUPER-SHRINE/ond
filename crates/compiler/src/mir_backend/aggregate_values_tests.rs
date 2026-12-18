use super::tests::{Fixture, execute, execute_steps, run};

#[test]
fn aggregate_values_compare_nested_leaves_and_operand_order() {
    let fixture = Fixture::new(
        r#"
package main
type Pair struct { Mark:u8; Text:string; Ref:*u32; Numbers:[2]f64 }
type List [2]Pair
type Empty struct {}
var order:u32
func record(step:u32, value:List) -> List { order = order * 10 + step; return value }
func calc() -> u32 {
    var items = &[2]u32{11, 11}
    var text = "!same"
    var z:f64
    var a = List{Pair{Mark:5, Text:text[1:5], Ref:&items[0], Numbers:[2]f64{z, 1.0}}}
    var b = List{Pair{Mark:5, Text:"same", Ref:&items[0], Numbers:[2]f64{-z, 1.0}}}
    if record(1, a) != record(2, b) || order != 12 { return 1 }
    if !(a == b) || !(Empty{} == Empty{}) || [0]Pair{} != [0]Pair{} { return 2 }
    b[1].Ref = &items[1]
    if a == b || !(a != b) { return 3 }
    b[1].Ref = nil
    b[0].Ref = &items[1]
    if a == b { return 4 }
    a[0].Numbers[1] = z / z
    if a == a || !(a != a) { return 5 }
    return 42
}
func main() { unsafe { *(4294934608 as raw *u32) = calc() } }
"#,
    );
    std::fs::write(
        fixture.0.join("ond.toml"),
        "[project]\nname = \"test\"\n[target.kagura]\nram = 131072\nstack = 8192\n",
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn aggregate_values_fold_sparse_constants_and_dispatch_switch() {
    run(
        r#"
type Key struct { Number:f32; Text:[2]string }
const SparseEqual = [1000000000]u8{} == [1000000000]u8{0}
const MissingEqual = Key{} == Key{Number:-0.0, Text:[2]string{""}}
const Nan = Key{Number:0.0 / 0.0}
const NanUnequal = Nan != Nan
func choose(key:Key) -> u32 {
    switch key {
    case Nan: return 1
    case Nan: return 2
    case Key{Number:-0.0, Text:[2]string{"hit"}}: return 42
    default: return 3
    }
}
func calc() -> u32 {
    if !SparseEqual || !MissingEqual || !NanUnequal || choose(Nan) != 3 { return 4 }
    var key = Key{Text:[2]string{"hit"}}
    return choose(key)
}"#,
        "calc()",
        42,
    );
}

#[test]
fn aggregate_values_reject_uncomparable_leaves_distinct_types_and_duplicate_cases() {
    for (declarations, body, expected) in [
        ("", "var x:[0][]u8; _ = x == x", "invalid binary operand"),
        (
            "type Key struct { p:raw *u32 }",
            "var x:Key; _ = x != x",
            "invalid binary operand",
        ),
        (
            "type Key struct { f:func() }",
            "var x:Key; switch x { default: }",
            "builtin equality",
        ),
        (
            "type A [2]u32; type B [2]u32",
            "var a:A; var b:B; _ = a == b",
            "expected",
        ),
        ("", "var x:[1]u32; _ = x < x", "invalid binary operand"),
        (
            "type Key struct { F:[2]f64; Text:string }",
            r#"var x:Key; switch x { case Key{}: case Key{Text:"", F:[2]f64{-0.0}}: }"#,
            "duplicate switch case",
        ),
    ] {
        let fixture = Fixture::new(&format!(
            "package main\n{declarations}\nfunc main() {{ {body} }}",
        ));
        let error = ond_compiler_core::compile_project(&fixture.0)
            .err()
            .unwrap();
        assert!(
            error
                .diagnostics()
                .iter()
                .any(|d| d.message.contains(expected)),
            "{body}: {error:?}"
        );
    }
}

#[test]
fn aggregate_values_map_keys_use_private_embedded_fields_across_packages() {
    let fixture = Fixture::new(
        r#"
package main
import "test/table"
type Empty struct {}
func main() {
    var a = table.MakeKey(1)
    var b = table.MakeKey(2)
    if a == b || a != table.MakeKey(1) { return }
    var entries = table.New()
    table.Put(entries, a)
    if entries[b] != 0 || entries[a] != 42 || len(entries) != 1 { return }
    var empty = make(map[Empty]u32)
    empty[Empty{}] = entries[a]
    unsafe { *(4294934608 as raw *u32) = empty[Empty{}] }
}"#,
    );
    std::fs::create_dir(fixture.0.join("table")).unwrap();
    std::fs::write(
        fixture.0.join("table/table.ond"),
        r#"
package table
type Entries map[Key]u32
type Hidden struct { private:[2]u32 }
type Key struct { Hidden; Flag:bool }
func MakeKey(seed:u32) -> Key { return Key{Hidden:Hidden{private:[2]u32{0,seed}}, Flag:true} }
func New() -> Entries { return make(Entries) }
func Put(entries:Entries, key:Key) { entries[key] = 42 }
"#,
    )
    .unwrap();
    let compilation = crate::pipeline::compile_project(&fixture.0).unwrap();
    ond_compiler_core::export::package(&compilation.hir, "test/table").unwrap();
    let image = crate::test_support::build_compilation(&compilation).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn aggregate_values_map_keys_survive_collection_and_use_value_hashes() {
    let fixture = Fixture::new(
        r#"
package main
type Key struct { Tiny:u8; Ref:[2]*u32; Text:[1]string; F:[2]f64 }
var Saved:map[Key]u32
func hold(p:*u32) {
    var from = []u8{42}
    var text = "@" + (from as string)
    var key = Key{Tiny:7, Ref:[2]*u32{nil,p}, Text:[1]string{text[1:2]}}
    Saved[key] = 42
    key.Tiny = 8
    Saved[key] = 1
    var z:f64
    key.F[1] = z / z
    Saved[key] = 2
    Saved[key] = 3
    delete(Saved, key)
    if Saved[key] != 0 { Saved[Key{}] = 4 }
}
func main() {
    Saved = make(map[Key]u32)
    var refs = &[2]u32{9, 9}
    hold(&refs[1])
    var i:u32
    for i < 400 { _ = make([]u8, 500); i += 1 }
    var z:f64
    var key = Key{Tiny:7, Ref:[2]*u32{nil,&refs[1]}, Text:[1]string{"*"}, F:[2]f64{z,-z}}
    var value, ok = Saved[key]
    if !ok || len(Saved) != 4 { return }
    delete(Saved, key)
    if len(Saved) != 3 || Saved[key] != 0 { return }
    key.Ref[1] = &refs[0]
    if Saved[key] != 0 { return }
    unsafe { *(4294934608 as raw *u32) = value }
}"#,
    );
    std::fs::write(
        fixture.0.join("ond.toml"),
        "[project]\nname = \"test\"\n[target.kagura]\nram = 131072\nstack = 8192\n",
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 6_000_000), 42);
}
