use super::tests::{Fixture, machine, run};
use crate::{
    linker::{LinkPlan, link_objects_with_debug},
    pipeline::compile_project,
};
use kagura::{Bus, FaultCode};
use ond_protocol::debug::DebugOperation;

#[test]
fn buffer_bytes_are_shared_by_value_and_accessible_as_raw() {
    run(
        r#"
type Slot struct { buffer: buffer; alloc: u32; free: u32 }
var Global = [1]Slot{Slot{buffer:alloc(33)}}
const Empty = [1]buffer{}

func first(slots: [1]Slot) -> buffer {
    return slots[0].buffer
}

func sample() -> u32 {
    var bytes = first(Global)
    defer free(bytes)
    if len(bytes) != 33 || bytes[32] != 0 { return 0 }
    bytes[32] = 41
    bytes[32]++
    bytes[32]--
    bytes[32] += 1
    var original = &bytes
    var zero = Empty[0]
    free(zero)
    free(alloc(0))
    if len(zero) != 0 { return 0 }
    unsafe {
        var ptr = (*original) as raw *u8
        if (ptr as u32) & 3 != 0 || ptr[32] != 42 { return 0 }
        ptr[1] = 7
    }
    if Global[0].buffer[1] != 7 { return 0 }
    bytes = zero
    return Global[0].buffer[32] as u32
}
"#,
        "sample()",
        42,
    );
}

#[test]
fn buffer_faults_report_the_operation_reason_and_source() {
    use DebugOperation::{BoundsCheck, ExplicitTrap, InvalidConversion};
    for (body, expected, message, location) in [
        ("var b=alloc(1); _ = b[1]", BoundsCheck, None, Some("b[1]")),
        (
            "var b:buffer; unsafe { _ = b as raw *u8 }",
            InvalidConversion,
            None,
            Some("b as raw *u8"),
        ),
        (
            "var b=alloc(1); var alias=b; free(b); free(alias)",
            ExplicitTrap,
            Some("buffer has been freed"),
            Some("free(alias)"),
        ),
        (
            "var b=alloc(1); var alias=b; defer free(b); free(alias)",
            ExplicitTrap,
            Some("buffer has been freed"),
            Some("free(b)"),
        ),
        (
            "var b=alloc(1); free(b); unsafe { _ = b as raw *u8 }",
            ExplicitTrap,
            Some("buffer has been freed"),
            Some("b as raw *u8"),
        ),
        (
            "alloc(4294967295)",
            ExplicitTrap,
            Some("managed allocation size overflow"),
            None,
        ),
        (
            "alloc(65536)",
            ExplicitTrap,
            Some("managed allocation failed"),
            None,
        ),
    ] {
        let entry = format!("func main() {{ {body} }}");
        let fixture = Fixture::new(&format!("package main\n{entry}\n"));
        let compilation = compile_project(&fixture.0).unwrap();
        let mut objects = vec![crate::test_support::startup_object(&[], "main.main")];
        objects.extend(compilation.objects);
        let linked = link_objects_with_debug(
            &objects,
            &compilation.debug_objects,
            &LinkPlan {
                read_only: None,
                memory_base: 0x1000,
                memory_size: 65536,
                stack_size: 8192,
                entry_symbol: "__ond.entry".into(),
                heap_base_symbol: "__ond_heap_base".into(),
                stack_bottom_symbol: "__ond_stack_bottom".into(),
            },
        )
        .unwrap();
        let (mut cpu, mut bus, _) = machine(&linked.image);
        let fault = (0..100_000)
            .find_map(|_| cpu.step(&mut bus).err())
            .unwrap_or_else(|| panic!("missing fault: {body}"));
        assert_eq!(fault.code(), FaultCode::InvalidInstruction, "{body}");
        assert_eq!(bus.read32(0xffff8040).unwrap(), 0xdeadbeef, "{body}");
        let pc = fault.faulting_pc();
        let range = linked
            .debug
            .ranges
            .iter()
            .filter(|range| range.start <= pc && pc < range.end)
            .min_by_key(|range| range.end - range.start)
            .unwrap();
        assert_eq!(range.operation, expected, "{body}");
        assert_eq!(range.message.as_deref(), message, "{body}");
        if let Some(fragment) = location {
            let source = range.source.as_ref().unwrap();
            assert_eq!(source.line, 2, "{body}");
            assert_eq!(
                source.column as usize,
                entry.find(fragment).unwrap() + 1,
                "{body}"
            );
        }
    }
}
