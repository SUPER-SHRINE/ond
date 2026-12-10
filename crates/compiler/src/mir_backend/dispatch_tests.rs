use super::tests::{Fixture, execute, run};

#[test]
fn variadic_prepares_arguments_once_and_preserves_slice_storage() {
    run(
        r#"
type Slice []u32
var trace:u32
var saved:[]u32
func step(value:u32) -> u32 { trace = trace * 10 + value; return value }
func pack(first:u32, rest:...u32) -> []u32 {
    if len(rest) != 0 { rest[0] += first }
    return rest
}
func prepare() -> func(u32, ...u32) -> []u32 { trace = 1; return pack }
func record(rest:...u32) { saved = rest }
func later(xs:[]u32) { defer record(xs...); xs[0] = 41 }
func laterPacked() { defer record(step(7), step(8)); trace = trace * 10 + 9 }
func calc() -> u32 {
    var values = prepare()(step(2), step(3), step(4))
    if trace != 1234 || len(values) != 2 || values[0] != 5 || values[1] != 4 { return 1 }
    if len(pack(0)) != 0 || cap(pack(0)) != 0 { return 2 }
    var named = Slice{0, 2, 3}
    var view = pack(3, named[1:3]...)
    if view[0] != 5 || named[1] != 5 || named[0] != 0 { return 3 }
    later(view)
    if saved[0] != 41 || named[1] != 41 { return 4 }
    var lambda = func(xs:...u32) -> u32 { return saved[0] + xs[0] }
    if lambda(1) != 42 { return 5 }
    trace = 0
    laterPacked()
    if trace != 789 || saved[0] != 7 || saved[1] != 8 { return 6 }
    return 42
}"#,
        "calc()",
        42,
    );
}

#[test]
fn variadic_dispatches_through_promoted_methods_and_interfaces_across_packages() {
    let fixture = Fixture::new(
        r#"
package main
import "test/lib"
type Wrap struct { lib.Meter }
func main() {
    var wrapped = Wrap{Meter:lib.Meter{Base:17}}
    var reduced = (wrapped as lib.Extended) as lib.Reader
    var values = []u32{2, 3}
    var value = wrapped.Add(1, values...) + reduced.Add(2, 1) + lib.Count()
    unsafe { *(4294934608 as raw *u32) = value }
}
"#,
    );
    std::fs::create_dir(fixture.0.join("lib")).unwrap();
    std::fs::write(
        fixture.0.join("lib/meter.ond"),
        r#"
package lib
type Meter struct { Base:u32 }
type Reader interface { Add(prefix:u32, ...u32) -> u32 }
type Extended interface { Reader; Read() -> u32 }
func (m:Meter) Add(prefix:u32, rest:...u32) -> u32 { return m.Base + prefix + rest[0] }
func (m:Meter) Read() -> u32 { return m.Base }
func Count(rest:...u32) -> u32 { return 2 + len(rest) }
"#,
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn switch_checks_builtin_equality_and_routes_fallthrough_return_and_loop_control() {
    run(
        r#"
type Key u32
var trace:u32
func subject(value:Key) -> Key { trace += 1; return value }
func choose(x:Key) -> u32 {
    switch subject(x) {
    default:
        var n:u32 = 90
        trace += n
        fallthrough
    case 1, 1 + 1:
        var n:u32 = 20
        trace += n
        fallthrough
    case 3:
        return trace
    }
}
func chooseString(text:string) -> u32 {
    switch text {
    case "q" + "\x00": return 2
    default: return 3
    }
}
func set(value:u32) { trace = value }
func delayed(value:u32) -> u32 {
    switch value {
    case 7:
        defer set(40)
        fallthrough
    default:
        return 2
    }
}
func calc() -> u32 {
    if choose(2) != 21 || choose(3) != 22 || choose(4) != 133 { return 1 }
    if chooseString("q\x00") != 2 || chooseString("q") != 3 { return 2 }
    var g:func()
    switch g { case nil: trace = 0; default: return 3 }
    for i := 0; i < 6; i += 1 {
        switch i {
        case 1: continue
        case 3: break
        default: trace += 1
        }
    }
    if trace != 2 { return 4 }
    var result = delayed(7)
    return trace + result
}"#,
        "calc()",
        42,
    );
}
