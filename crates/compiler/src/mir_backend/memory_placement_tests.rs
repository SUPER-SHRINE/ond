//! Observe Bss and promoted allocations through linked symbols and execution.
use super::*;
use crate::ir::object::SectionKind;
const RESULT: u32 = 0x20000100;
const SOURCE: &str = r###"package main
var Global: u32 = 3
var Escaped: *u32
var Child: *u32
var Trace: u32
func output(i:u32, value:u32) { unsafe { var out=536871168 as raw *u32; out[i]=value } }
func nested(parent: *u32) {
    var child: u32 = 11
    Child = &child
    defer func(p: *u32) {
        *p += 1
        output(2, *p)
        Trace = Trace * 10 + 2
    }(Child)
    *parent += child
    Trace = Trace * 10 + 1
}
func visit() -> u32 {
    var local: u32 = 7
    Escaped = &local
    defer func(p: *u32) {
        *p += 1
        output(1, *p)
        Trace = Trace * 10 + 4
    }(Escaped)
    nested(&local)
    Trace = Trace * 10 + 3
    return local
}
func main() {
    var result = visit()
    output(0, result)
    output(3, Trace)
    output(4, Global)
}
"###;

fn observe() -> (crate::linker::LinkedImage, [u32; 5], [u32; 2]) {
    let fixture = Fixture::new(SOURCE);
    fs::write(
        fixture.0.join("ond.toml"),
        "[project]\nname = \"test\"\n[target.kagura]\nram = 8388608\nstack = 1048576\n",
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    let (mut cpu, mut bus, top) = machine(&image);
    bus.map_device(0x20000000, 0x200, Ram::new(0x200)).unwrap();
    for offset in 0..64 {
        bus.write32(RESULT + offset * 4, 0xdeadbeef).unwrap();
    }
    let mut exited = false;
    for _ in 0..200_000 {
        cpu.step(&mut bus).unwrap();
        if bus.read32(EXIT).unwrap() != 0xdeadbeef {
            exited = true;
            break;
        }
    }
    assert!(exited, "MEM-02 instruction limit");
    assert_eq!(bus.read32(EXIT).unwrap(), 0);
    assert_eq!(cpu.reg(14), top);
    for register in 7..=11 {
        assert_eq!(cpu.reg(register), 0xabcd0000 + register as u32);
    }
    let words = std::array::from_fn(|index| bus.read32(RESULT + index as u32 * 4).unwrap());
    let bases = ["main.Escaped", "main.Child"].map(|symbol| {
        let address = image.symbols[symbol];
        assert_eq!(bus.read32(address + 4).unwrap(), 0);
        bus.read32(address).unwrap()
    });
    (image, words, bases)
}
#[test]
fn memory_placement_uses_bss_for_globals() {
    let (image, _, _) = observe();
    let pointer = image.symbols["main.Global"];
    assert_eq!(pointer % 4, 0);
    assert!(
        image.sections.iter().any(|s| s.kind == SectionKind::Bss
            && pointer >= s.load_address
            && pointer
                .checked_add(4)
                .is_some_and(|end| end <= s.load_address + s.memory_size)),
        "MEM-02 Global must be in Bss: {pointer:#x}, {:?}",
        image.sections
    );
    assert!(pointer + 4 <= image.stack_bottom || pointer >= image.stack_top);
}
#[test]
fn escaped_local_storage_survives_return_and_deferred_updates() {
    let (image, words, [l, c]) = observe();
    for pointer in [l, c] {
        assert_eq!(pointer % 4, 0);
        assert!(
            pointer >= image.heap_base
                && pointer
                    .checked_add(4)
                    .is_some_and(|end| end <= image.stack_bottom),
            "MEM-02 promoted allocation pointer={pointer:#x}"
        );
    }
    assert!(l + 4 <= c || c + 4 <= l);
    assert_eq!(words, [18, 19, 12, 1234, 3]);
}
