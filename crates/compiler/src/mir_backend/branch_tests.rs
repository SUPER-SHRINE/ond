//! Long branches are executed by the real CPU, not interpreted by a test MIR VM.
use super::{
    tests::{Fixture, execute, execute_steps, machine, run},
    *,
};
use kagura::{Bus, Cpu, DefaultBus};
use ram::Ram;

#[test]
fn deferred_calls_snapshot_each_arrival_and_run_in_lifo_order() {
    let declarations = "
        var State:u32
        func mark(value:u32){State=State*10+value}
        func work(mode:u32)->u32{
            defer mark(1)
            if mode==1 {defer mark(2);return 7}
            if mode==2 {return 8}
            var observed=3 as u32
            defer mark(observed)
            observed=4
            return 9
        }";
    run(declarations, "work(1)*100+State", 721);
    run(declarations, "work(2)*100+State", 801);
    run(declarations, "work(3)*100+State", 931);
    run(
        "
        var State:u32
        func mark(n:u32)->u32 { State=State*10+n; return 99 }
        func arg(n:u32)->u32 { State=State*10+n; return n+4 }
        func work()->u32 {
            for n := 1 as u32; n < 4; n += 1 {
                defer mark(arg(n))
            }
            return State
        }",
        "work()*1000000+State",
        123_123_765,
    );
}

#[test]
fn lambdas_snapshot_locals_transitively_and_call_with_standard_signatures() {
    run(
        r#"
        func build(value:u32)->(func()->u32,func()->u32) {
            var number = value
            var p = &number
            var factory = func() -> func()->u32 {
                return func()->u32 { return number }
            }
            value += 10
            number += 1
            var shared = func()->u32 { *p += 1; return *p }
            return factory(), shared
        }
        func calc()->u32 {
            var snapshot, shared = build(17)
            if snapshot == nil || nil == shared || sizeof(func()) != 8 { return 1 }
            var absent:func()
            if absent != nil { return 2 }
            var a = func(x:u32)->u32 { return x+1 }(1)
            var b = (func()->u32 {return 4})()
            return snapshot() + shared() + a + b
        }"#,
        "calc()",
        42,
    );
}

#[test]
fn deferred_methods_and_iifes_retain_receivers_and_discard_results() {
    run(
        r#"
        type T struct { n:u32 }
        type Recorder interface { Mark(u32)->u32 }
        var Trace:u32
        func (t:T) Mark(x:u32)->u32 { Trace=Trace*10+t.n+x; return 99 }
        func save() {
            var t=T{n:1}
            var through=t as Recorder
            defer through.Mark(2)
            defer t.Mark(3)
            defer func(){ Trace=Trace*10+t.n+4 }()
            t.n=8
            through = t as Recorder
        }
        func calc()->u32 { save(); return Trace }"#,
        "calc()",
        543,
    );
}

#[test]
fn nil_function_call_checks_the_saved_callee_after_its_arguments() {
    let fixture = Fixture::new(
        r#"
package main
var Current:func(u32)
func use(_:u32) {}
func effect()->u32 {
    Current = use
    unsafe { *(4294934608 as raw *u32) = 42 }
    return 1
}
func main(){ Current(effect()) }
"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, _) = machine(&image);
    let fault = (0..10_000)
        .find_map(|_| cpu.step(&mut bus).err())
        .expect("nil function call traps");
    assert_eq!(fault.code(), kagura::FaultCode::InvalidInstruction);
    assert_eq!(bus.read32(4294934608).unwrap(), 42);
}

#[test]
fn deferred_records_and_function_environments_root_values_during_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Node struct { n:u32; padding:[20]u32 }
var Trace:u32
var Global:func(u32)->u32
func item(n:u32)->*Node { return &Node{n:n} }
func churn() {
    for n := 0 as u32; n < 60; n += 1 { item(n) }
}
func prepare() {
    var p=item(17)
    Global=func(x:u32)->u32 {
        var address=&x
        churn()
        return p.n+*address
    }
}
func hold()->*Node {
    var p=item(19)
    defer func() { churn(); Trace=p.n }()
    return item(23)
}
func holdNamed()->(result:*Node) {
    var p=item(19)
    var resultRef=&result
    defer func() { churn(); Trace=p.n; (*resultRef).n += 1 }()
    result=item(22)
    return result
}
func main(){
    prepare()
    churn()
    var calc=Global
    Global=nil
    if calc(25) != 42 { return }
    var p=hold()
    if Trace+p.n != 42 { return }
    var q=holdNamed()
    unsafe { *(4294934608 as raw *u32) = Trace+q.n }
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
    assert_eq!(execute_steps(&image, 4_000_000), 42);
}

#[test]
fn cross_package_closure_marshals_environment_after_indirect_return_buffer() {
    let fixture = Fixture::new(
        r#"
package main
import "test/lib"
func main(){
    var callback=lib.Build(17)
    var record, last=callback(1,2,3,4,5,6)
    if record[0] != 17 || record[1] != 15 || last != 6 { return }
    unsafe { *(4294934608 as raw *u32) = record[0]+record[1]+last+4 }
}
"#,
    );
    std::fs::create_dir(fixture.0.join("lib")).unwrap();
    std::fs::write(
        fixture.0.join("lib/lib.ond"),
        r#"
package lib
func Build(snapshot:u32)->func(u32,u32,u32,u32,u32,u32)->([2]u32,u32) {
    return func(a:u32,b:u32,c:u32,d:u32,e:u32,f:u32)->([2]u32,u32) {
        return [2]u32{snapshot,a+b+c+d+e},f
    }
}
"#,
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute(&image), 42);
}

#[test]
fn conditional_local_islands_execute_both_directions_and_skip_literals() {
    for delta in [32767i32, 32768, -32768, -32769] {
        for condition in [0, 1] {
            let mut e = emit::Emitter::default();
            let target = e.label();
            let (at, destination);
            if delta > 0 {
                at = 0;
                e.branch(1, target, Span::synthetic());
                e.words.resize(delta as usize + 1, 0);
                destination = e.words.len();
                e.bind(target);
                e.trap();
            } else {
                destination = 0;
                e.bind(target);
                e.words.resize((-delta - 1) as usize, 0);
                at = e.words.len();
                e.branch(1, target, Span::synthetic());
                e.trap();
            }
            let (bytes, _) = e.finish().unwrap();
            // Repeat at different bases to prove the local literal is relative.
            for base in [0x1000, 0x90000] {
                let mut bus = DefaultBus::new();
                bus.map_device(base, 0x40000, Ram::new(0x40000)).unwrap();
                for (i, byte) in bytes.iter().enumerate() {
                    bus.write8(base + i as u32, *byte).unwrap();
                }
                let mut cpu = Cpu::new();
                for r in 1..=15 {
                    cpu.set_reg(r, 0xaabb0000 + r as u32);
                }
                cpu.set_reg(1, condition);
                cpu.set_pc(base + at as u32 * 4);
                let goal = base + if condition == 0 { destination } else { at + 7 } as u32 * 4;
                for _ in 0..6 {
                    cpu.step(&mut bus).unwrap();
                    if cpu.pc() == goal {
                        break;
                    }
                }
                assert_eq!(cpu.pc(), goal, "delta={delta}, condition={condition}");
                assert_eq!(cpu.reg(1), condition);
                for r in 2..=15 {
                    if condition == 0
                        && !(-32768..=32767).contains(&delta)
                        && (12..=13).contains(&r)
                    {
                        continue;
                    }
                    assert_eq!(cpu.reg(r), 0xaabb0000 + r as u32);
                }
            }
        }
    }
}

fn large_config() -> crate::ProjectConfig {
    crate::ProjectConfig {
        ram_size: 8 * 1024 * 1024,
        stack_size: 262144,
    }
}

#[test]
fn far_startup_initializer_calls_stack_arguments_and_function_addresses_execute() {
    let fixture = Fixture::new(
        "package main\n
        var State:u32=23
        func sum(a:u32,b:u32,c:u32,d:u32,e:u32,f:u32,g:u32)->u32 {return a+b+c+d+e+f+g+State}
        func Padding(){var buf:[34000]u8;buf[33999]=1}
        func main(){ unsafe { var direct=sum(1,2,3,4,5,6,7);var indirect= sum;
            *(4294934608 as u32 as raw *u32) = direct+indirect(7,6,5,4,3,2,1) } }",
    );
    let project = fixture.core();
    let objects = codegen_objects(&project).unwrap();
    let symbols = &objects[0].symbols;
    let at = |name: &str| symbols.iter().find(|s| s.name == name).unwrap().offset;
    assert!(at("main.main") - at("main.sum") > 131072);
    let bytes = crate::test_support::build_image(&project, large_config()).unwrap();
    assert_eq!(execute(&bytes), 102);
}

#[test]
fn large_loop_and_conditional_edges_execute_from_source() {
    for flag in ["false", "true"] {
        let fixture = Fixture::new(&format!(
            "package main\n
            func loop(flag:bool)->u32 {{var n:u32;for n<2 {{
                if flag {{var buf:[34000]u8;buf[33999]=1}}
                n=n+1
            }};return n}}
            func main(){{ unsafe {{ *(4294934608 as u32 as raw *u32) = loop({flag}) }} }}"
        ));
        let project = fixture.core();
        let objects = codegen_objects(&project).unwrap();
        assert!(
            objects[0]
                .symbols
                .iter()
                .find(|s| s.name == "main.loop")
                .unwrap()
                .size
                > 131072
        );
        assert_eq!(
            execute_steps(
                &crate::test_support::build_image(&project, large_config()).unwrap(),
                1_000_000
            ),
            2
        );
    }
}
