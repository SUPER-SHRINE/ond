use super::tests::{Fixture, execute, execute_steps, machine, run};
use crate::ir::object::{RelocationKind, SectionKind};
use crate::linker::interface_tables::ADAPTER_PREFIX;
use kagura::Bus;
use ond_protocol::debug::DebugOperation;

#[test]
fn composition_direct_adapter_preserves_receiver_evaluation_and_safepoint() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { value:u32 }
type Box struct { child:*Node; pad:[8]u32 }
type Reader interface { Read() -> u32 }
type Picker interface { Pick(u32, u32) -> u32 }
type Middle interface { Picker; Z() }
type Wide interface { Middle; A() }
func (v:Box) A() {}
func (v:Box) Z() {}
func (v:Box) Read() -> u32 { return v.child.value }
func (v:Box) Pick(a:u32, b:u32) -> u32 {
    var i:u32
    for i < 60 { _ = make([]u32, 40); i += 1 }
    return v.child.value + a + b
}
var source:Box
var trace:u32
func snapshot() -> Box { trace = 1; return source }
func step(n:u32) -> u32 { trace = trace * 10 + n; source.child = nil; return n }
func direct() -> u32 {
    return (((snapshot() as Wide) as Middle) as Picker).Pick(step(2), step(3))
}
func plain(v:Box) -> u32 { return (v as Reader).Read() }
func unknown(v:Reader) -> u32 { return v.Read() }
func reference(v:*Box) -> u32 { return (v as Reader).Read() }
func method(v:Box) -> u32 { var read = (v as Reader).Read; return read() }
func merged(flag:bool, left:Box, right:Box) -> u32 {
    var choice:Reader
    if flag { choice = left as Reader } else { choice = right as Reader }
    return choice.Read()
}
func main() {
    var left = Box{child:&Node{value:1}}
    var right = Box{child:&Node{value:2}}
    if plain(left) != 1 || unknown(left as Reader) != 1 || reference(&right) != 2 || method(right) != 2 { return }
    if merged(true, left, right) != 1 || merged(false, left, right) != 2 { return }
    source = Box{child:&Node{value:37}}
    var answer = direct()
    if trace != 123 { return }
    unsafe { *(4294934608 as raw *u32) = answer }
}
"#,
    );
    let compilation = crate::compile_project(&fixture.0).unwrap();
    let object = &compilation.objects[0];
    let direct_calls = object
        .relocations
        .iter()
        .filter(|r| r.kind == RelocationKind::CallSlot && r.target.starts_with(ADAPTER_PREFIX))
        .collect::<Vec<_>>();
    assert_eq!(direct_calls.len(), 2);
    let debug = &compilation.debug_objects[0];
    for (name, key_index) in [("main.direct", ".1"), ("main.plain", ".0")] {
        let function = debug.functions.iter().find(|f| f.symbol == name).unwrap();
        let call = direct_calls
            .iter()
            .find(|r| (function.offset..function.offset + function.size).contains(&r.offset))
            .unwrap();
        assert_eq!((call.section, call.addend), (SectionKind::Text, 0));
        assert!(call.target.ends_with(key_index));
        let range = debug
            .ranges
            .iter()
            .find(|r| {
                r.function == name
                    && r.operation == DebugOperation::Call
                    && r.start <= call.offset
                    && call.offset + 24 <= r.end
            })
            .unwrap();
        assert!(range.source.as_ref().unwrap().path.ends_with("main.ond"));
        let site = object
            .symbols
            .iter()
            .find(|s| {
                s.name
                    .starts_with(&format!("{}{name}.", super::gc::SITE_PREFIX))
                    && s.offset == call.offset
            })
            .unwrap();
        let site_ref = object
            .relocations
            .iter()
            .find(|r| r.target == site.name)
            .unwrap();
        let rodata = object
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Rodata)
            .unwrap();
        let frame_start = site_ref.offset as usize + 4;
        assert_eq!(
            &rodata.data[frame_start..frame_start + 4],
            &function.frame_size.to_le_bytes()
        );
    }
    for name in ["main.unknown", "main.reference", "main.merged"] {
        assert!(debug.ranges.iter().any(
            |r| r.function == name && r.message.as_deref() == Some("nil interface method call")
        ));
    }

    let image = crate::test_support::build_compilation(&compilation).unwrap();
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack=8192\nram={}\n",
            image.heap_base - 0x1000 + 512 + 8192
        ),
    )
    .unwrap();
    let image = crate::test_support::build_compilation(&compilation).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, 512);
    assert_eq!(execute_steps(&image, 1_500_000), 42);
}

#[test]
fn composition_captures_value_and_reference_receivers_before_arguments() {
    run(
        r#"
type Item struct { Value:u32 }
func (v:Item) Read() -> u32 { return v.Value }
func (v:Item) With(extra:u32) -> u32 { return v.Value + extra }
func (v:*Item) Set(next:u32) { v.Value = next }
type Inner struct { padding:u32; Item }
type Outer struct { prefix:u32; Inner }
type Reader interface { Read() -> u32; With(u32) -> u32 }
type Mutable interface { Reader; Set(u32) }
type Managed *Item
func (v:Managed) Read() -> u32 { return v.Value }
type ReadOnly interface { Read() -> u32 }
type Record struct { Field:Reader }
const Empty = Record{}
var Current:Reader
var value:Outer
func change() -> u32 {
    Current = (&value) as Reader
    return 0
}
func calc() -> u32 {
    if Empty.Field != nil { return 0 }
    value.Value = 3
    var snapshot = value as Reader
    var reference = (&value) as Mutable
    var local:Outer
    local.Set(9)
    if local.Read() != 9 { return 1 }
    reference.Set(39)
    if value.Inner.Item.Value != 39 { return 2 }
    var slots:[2]Reader
    slots[0] = snapshot
    slots[1] = reference as Reader
    Current = slots[0]
    var captured = Current.With(change())
    if captured != 3 || Current.Read() != 39 { return 3 }
    var missing:*Outer = nil
    var nothing = missing as Mutable
    if nothing != nil || nil != nothing as Reader { return 4 }
    var defined:Managed = nil
    if defined as ReadOnly != nil { return 5 }
    defined = (&value.Item) as Managed
    if (defined as ReadOnly).Read() != 39 { return 6 }
    return captured + slots[1].Read()
}"#,
        "calc()",
        42,
    );
}

#[test]
fn composition_dispatches_and_projects_across_packages_with_whole_abi_values() {
    let fixture = Fixture::new(
        r#"
package main
import "test/lib"
import "test/peer"
type Wrapped struct { lib.Base }
func main() {
    (lib).Prepare()
    var inRegister, ok = lib.Direct(lib.Current)
    var combined, wide = lib.Current.Check(1, 2, 3, inRegister, 4)
    if !ok || wide != 10 || lib.Access(combined as lib.Reader) != 19 { return }
    var wrapped = Wrapped{Base:lib.Make(23)}
    if wrapped.Value != 23 || wrapped.Read() != 23 { return }
    var reduced = combined as peer.Reader
    var also = wrapped as peer.Reader
    var answer = peer.Get(reduced) + peer.Get(also)
    unsafe { *(4294934608 as raw *u32) = answer }
}
"#,
    );
    for (package, body) in [
        (
            "lib",
            r#"
package lib
type inside struct { Value:u32 }
func (v:inside) Read() -> u32 { return v.Value }
type Base struct { inside }
func Make(v:u32) -> Base { return Base{inside:inside{Value:v}} }
func (v:Base) Seal() -> u32 { return v.Value }
func (v:Base) Check(a:u32, b:u32, c:u32, item:Wide, d:u32) -> (Wide,u64) {
    return item, (a + b + c + d) as u64
}
type Reader interface { Read() -> u32; Seal() -> u32 }
type Wide interface { Reader; Check(u32, u32, u32, Wide, u32) -> (Wide,u64) }
var Current:Wide
func Prepare() { Current = Make(19) as Wide }
func Access(v:Reader) -> u32 { return v.Seal() }
func Direct(v:Wide) -> (Wide,bool) { return v, v != nil }
"#,
        ),
        (
            "peer",
            r#"
package peer
type Reader interface { Read() -> u32 }
func Get(v:Reader) -> u32 { return v.Read() }
"#,
        ),
    ] {
        std::fs::create_dir(fixture.0.join(package)).unwrap();
        std::fs::write(fixture.0.join(package).join("source.ond"), body).unwrap();
    }
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn composition_roots_boxes_receivers_and_interface_arguments_through_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { value:u32 }
type Box struct { child:*Node; pad:[8]u32 }
type Reader interface { Read() -> u32; Pick(Reader) -> u32 }
func (v:Box) Read() -> u32 { return v.child.value }
func (v:Box) Pick(other:Reader) -> u32 {
    var i:u32
    for i < 60 { _ = make([]u32, 40); i += 1 }
    return v.child.value + other.Read()
}
var roots:[2]Reader
func node(value:u32) -> *Node { return &Node{value:value} }
func prepare() {
    var first = node(17)
    var second = node(25)
    _ = make([]u32, 114)
    roots[0] = Box{child:first} as Reader
    roots[1] = (&Box{child:second}) as Reader
}
func main() {
    prepare()
    var answer = roots[0].Pick(roots[1])
    unsafe { *(4294934608 as raw *u32) = answer }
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
fn composition_nil_call_traps_after_argument_side_effects() {
    let fixture = Fixture::new(
        r#"
package main
type Value struct {}
type Reader interface { Read(u32) }
func (value:Value) Read(_:u32) {}
var Current:Reader
func effect() -> u32 {
    Current = Value{} as Reader
    unsafe { *(4294934608 as raw *u32) = 42 }
    return 1
}
func main() { Current.Read(effect()) }
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = machine(&image);
    let fault = (0..10_000)
        .find_map(|_| cpu.step(&mut bus).err())
        .expect("nil interface dispatch traps");
    assert_eq!(fault.code(), kagura::FaultCode::InvalidInstruction);
    assert_eq!(bus.read32(4294934608).unwrap(), 42);
}

#[test]
fn method_value_of_nil_interface_traps_after_argument_side_effects() {
    let fixture = Fixture::new(
        r#"
package main
type Value struct {}
type Reader interface { Read(u32) }
func (value:Value) Read(_:u32) {}
var Current:Reader
func effect() -> u32 {
    unsafe { *(4294934608 as raw *u32) = 42 }
    return 1
}
func main() {
    var f = Current.Read
    if f == nil { return }
    Current = Value{} as Reader
    f(effect())
}
"#,
    );
    let compilation = crate::pipeline::compile_project(&fixture.0).unwrap();
    let trap = compilation
        .debug_objects
        .iter()
        .flat_map(|object| &object.ranges)
        .find(|range| range.message.as_deref() == Some("nil interface method call"))
        .expect("nil dispatch has debug metadata");
    let source = trap.source.as_ref().expect("trap source");
    assert!(source.path.ends_with("main.ond"));
    assert_eq!((source.line, source.column), (12, 13));
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = machine(&image);
    let fault = (0..10_000)
        .find_map(|_| cpu.step(&mut bus).err())
        .expect("nil interface method value traps when called");
    assert_eq!(fault.code(), kagura::FaultCode::InvalidInstruction);
    assert_eq!(bus.read32(4294934608).unwrap(), 42);
}

#[test]
fn method_values_bind_qualified_globals_and_preserve_field_calls() {
    let fixture = Fixture::new(
        r#"
package main
import "test/lib"
func main() {
    lib.Prepare()
    lib.Item.Set(17)
    var read = lib.Item.Value
    var set = (&lib.Item).Set
    set(23)
    var field = lib.Holder.Run
    var sum = read() + lib.Item.Value() + field() + lib.Holder.Run()
    unsafe { *(4294934608 as raw *u32) = sum }
}
"#,
    );
    std::fs::create_dir(fixture.0.join("lib")).unwrap();
    std::fs::write(
        fixture.0.join("lib/source.ond"),
        r#"
package lib
type Counter struct { value:u32 }
func (c:Counter) Value() -> u32 { return c.value }
func (c:*Counter) Set(value:u32) { c.value = value }
var Item:Counter
func increment() -> u32 { return 1 }
var Holder:struct { Run:func() -> u32 }
func Prepare() { Holder.Run = increment }
"#,
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn method_values_root_captured_receiver_storage_through_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { value:u32 }
func (n:*Node) Read() -> u32 { return n.value }
type Reader interface { Read() -> u32 }
func makePointerValue() -> func() -> u32 { return (&Node{value:19}).Read }
func makeInterfaceValue() -> func() -> u32 { return ((&Node{value:23}) as Reader).Read }
var direct:func() -> u32
var dynamic:func() -> u32
func main() {
    direct = makePointerValue()
    dynamic = makeInterfaceValue()
    var i:u32
    for i < 60 { _ = make([]u32, 40); i += 1 }
    unsafe { *(4294934608 as raw *u32) = direct() + dynamic() }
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
fn method_value_selection_preserves_fields_competing_with_implicit_address_methods() {
    run(
        r#"
type A struct {}
func (a:*A) Read() {}
type B struct { Read:u32 }
type D struct { A; B }
func calc() -> u32 {
    var d:D
    d.Read = 42
    return d.Read
}
"#,
        "calc()",
        42,
    );
}

#[test]
fn method_value_finishes_a_constant_receiver_after_exact_arithmetic() {
    run(
        r#"
type Small u8
func (s:Small) Get() -> u8 { return s as u8 }
func calc() -> u32 {
    var bound = (((250 as Small) + 10) - 218).Get
    return bound() as u32
}
"#,
        "calc()",
        42,
    );
}
