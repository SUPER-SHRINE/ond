//! Observe actual Kagura bus accesses, not only the final aggregate value.
use super::tests::{Fixture, machine};
use crate::linker::LinkedOutput;
use kagura::{Bus, BusFault, DefaultBus, FaultCode};
use ond_protocol::debug::DebugRange;
use ram::Ram;
use std::ops::Range;
const BASE: u32 = 0x20000000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Access {
    write: bool,
    offset: u32,
    width: u32,
}
struct TraceBus {
    inner: DefaultBus,
    trace: Vec<Access>,
    fault: Option<Access>,
    base: u32,
    map_value: Option<MapValueProbe>,
}

struct MapValueProbe {
    heap: Range<u32>,
    address: Option<u32>,
    read_pcs: Vec<u32>,
    pc: u32,
    reject_read: Option<usize>,
}
impl TraceBus {
    fn access(&mut self, write: bool, addr: u32, width: u32) -> Result<(), BusFault> {
        if (self.base..self.base + 64).contains(&addr) {
            let a = Access {
                write,
                offset: addr - self.base,
                width,
            };
            self.trace.push(a);
            if self.fault == Some(a) {
                return Err(BusFault);
            }
        }
        Ok(())
    }
}
macro_rules! read {
    ($name:ident,$ty:ty,$width:expr) => {
        fn $name(&mut self, addr: u32) -> Result<$ty, BusFault> {
            self.access(false, addr, $width)?;
            self.inner.$name(addr)
        }
    };
}
macro_rules! write {
    ($name:ident,$ty:ty,$width:expr) => {
        fn $name(&mut self, addr: u32, v: $ty) -> Result<(), BusFault> {
            self.access(true, addr, $width)?;
            self.inner.$name(addr, v)
        }
    };
}
impl Bus for TraceBus {
    read!(read8, u8, 1);
    read!(read16, u16, 2);
    fn read32(&mut self, addr: u32) -> Result<u32, BusFault> {
        self.access(false, addr, 4)?;
        if let Some(probe) = &mut self.map_value
            && probe.address == Some(addr)
        {
            probe.read_pcs.push(probe.pc);
            if probe.reject_read == Some(probe.read_pcs.len()) {
                return Err(BusFault);
            }
        }
        self.inner.read32(addr)
    }
    write!(write8, u8, 1);
    write!(write16, u16, 2);
    fn write32(&mut self, addr: u32, value: u32) -> Result<(), BusFault> {
        self.access(true, addr, 4)?;
        self.inner.write32(addr, value)?;
        if let Some(probe) = &mut self.map_value
            && value == 10
            && probe.heap.contains(&addr)
        {
            assert!(
                probe.address.replace(addr).is_none(),
                "multiple heap writes of 10"
            );
        }
        Ok(())
    }
}

pub(super) const SENTINEL: u32 = 0xdeadbeef;

pub(super) struct MapObservation<'a> {
    pub steps: usize,
    pub peak: u32,
    pub value: u32,
    pub exit: u32,
    pub reads: Vec<u32>,
    pub fault: Option<(FaultCode, u32, &'a DebugRange)>,
}

pub(super) fn observe_map_iteration(
    linked: &LinkedOutput,
    reject_read: Option<usize>,
) -> MapObservation<'_> {
    const EXIT: u32 = 0xffff8040;
    const OUTPUT: u32 = 0xffff8050;
    let (mut cpu, mut inner, top) = machine(&linked.image);
    inner.write32(OUTPUT, SENTINEL).unwrap();
    let symbols = &linked.image.symbols;
    let mut bus = TraceBus {
        inner,
        trace: vec![],
        fault: None,
        base: BASE,
        map_value: Some(MapValueProbe {
            heap: symbols["__ond_heap_base"]..symbols["__ond_stack_bottom"],
            address: None,
            read_pcs: vec![],
            pc: 0,
            reject_read,
        }),
    };
    let mut low = top;
    for steps in 1..=100_000 {
        bus.map_value.as_mut().unwrap().pc = cpu.pc();
        let fault = cpu.step(&mut bus).err();
        low = low.min(cpu.reg(14));
        let exit = bus.inner.read32(EXIT).unwrap();
        if fault.is_some() || exit != SENTINEL {
            let probe = bus.map_value.unwrap();
            if reject_read.is_some() || fault.is_none() {
                assert!(probe.address.is_some(), "map value was never written");
            }
            return MapObservation {
                steps,
                peak: top - low,
                value: bus.inner.read32(OUTPUT).unwrap(),
                exit,
                reads: probe.read_pcs,
                fault: fault.map(|fault| {
                    let pc = fault.faulting_pc();
                    let range = linked
                        .debug
                        .ranges
                        .iter()
                        .filter(|r| r.start <= pc && pc < r.end)
                        .min_by_key(|r| r.end - r.start)
                        .unwrap();
                    (fault.code(), pc, range)
                }),
            };
        }
    }
    panic!("CPU step limit");
}

fn run(source: &str, fault: Option<Access>) -> (TraceBus, bool) {
    let f = Fixture::new(source);
    let bytes = crate::test_support::compile_image(&f.0).unwrap();
    let (mut cpu, mut inner, _) = machine(&bytes);
    let base = bytes.symbols.get("main.Values").copied().unwrap_or(BASE);
    if base == BASE {
        inner.map_device(BASE, 64, Ram::new(64)).unwrap();
    }
    for n in 0..64 {
        inner.write8(base + n, 0xcc).unwrap();
    }
    inner.write8(base, 11).unwrap();
    inner.write16(base + 2, 1234).unwrap();
    inner.write8(base + 4, 22).unwrap();
    let mut bus = TraceBus {
        inner,
        trace: vec![],
        fault,
        base,
        map_value: None,
    };
    for _ in 0..200000 {
        if let Err(error) = cpu.step(&mut bus) {
            if fault.is_some() {
                assert_eq!(error.code(), FaultCode::BusFault);
            }
            return (bus, true);
        }
        if bus.inner.read32(0xffff8040).unwrap() != 0xdeadbeef {
            return (bus, false);
        }
    }
    panic!("CPU step limit");
}
const COPY: &str = "package main\ntype S struct{a:u8;b:u16;c:u8;}\nvar Values:struct{source:S;gap:[10]u8;target:S;tail:[42]u8}\nfunc main(){var p=&Values.source;var q=&Values.target;*q=*p}";
fn accesses() -> Vec<Access> {
    vec![
        Access {
            write: false,
            offset: 0,
            width: 1,
        },
        Access {
            write: false,
            offset: 2,
            width: 2,
        },
        Access {
            write: false,
            offset: 4,
            width: 1,
        },
        Access {
            write: true,
            offset: 16,
            width: 1,
        },
        Access {
            write: true,
            offset: 18,
            width: 2,
        },
        Access {
            write: true,
            offset: 20,
            width: 1,
        },
    ]
}

#[test]
fn raw_pointer_mmio_uses_scalar_widths_in_order_with_wrapping_index() {
    let (mut bus, fault) = run(
        r#"package main
func echo(p: raw *u32) -> raw *u32 { return p }
func main() {
    unsafe {
        var bytes = 0x20000000 as raw *u8
        var halves = 0x20000000 as raw *u16
        var words = echo(0xfffffffc as raw *u32)
        var wrap: u32 = 0x48000001
        var first = *bytes
        var second = halves[1]
        words[wrap] = first as u32 + second as u32
        bytes[4] = words[wrap] as u8
        bytes[4] += 1
        words[wrap + 2] = words as u32
    }
}
"#,
        None,
    );
    assert!(!fault);
    let expected = [
        (false, 0, 1),
        (false, 2, 2),
        (true, 0, 4),
        (false, 0, 4),
        (true, 4, 1),
        (false, 4, 1),
        (true, 4, 1),
        (true, 8, 4),
    ];
    assert_eq!(
        bus.trace,
        expected.map(|(write, offset, width)| Access {
            write,
            offset,
            width
        })
    );
    assert_eq!(bus.inner.read32(BASE).unwrap(), 1245);
    assert_eq!(bus.inner.read8(BASE + 4).unwrap(), 222);
    assert_eq!(bus.inner.read32(BASE + 8).unwrap(), 0xffff_fffc);
}

#[test]
fn ordered_copy_reads_snapshot_before_writes_and_ignores_padding() {
    let (mut bus, fault) = run(COPY, None);
    assert!(!fault);
    assert_eq!(bus.trace, accesses());
    assert_eq!(bus.inner.read8(bus.base + 16).unwrap(), 11);
    assert_eq!(bus.inner.read16(bus.base + 18).unwrap(), 1234);
    assert_eq!(bus.inner.read8(bus.base + 20).unwrap(), 22);
    assert_eq!(bus.inner.read8(bus.base + 17).unwrap(), 0xcc);
    assert_eq!(bus.inner.read8(bus.base + 21).unwrap(), 0xcc);
}
#[test]
fn source_fault_never_starts_destination_and_write_fault_does_not_rollback() {
    let all = accesses();
    let (mut bus, fault) = run(COPY, Some(all[1]));
    assert!(fault);
    assert_eq!(bus.trace, all[..2]);
    for i in 16..22 {
        assert_eq!(bus.inner.read8(bus.base + i).unwrap(), 0xcc);
    }
    let (mut bus, fault) = run(COPY, Some(all[4]));
    assert!(fault);
    assert_eq!(bus.trace, all[..5]);
    assert_eq!(bus.inner.read8(bus.base + 16).unwrap(), 11);
    assert_eq!(bus.inner.read8(bus.base + 18).unwrap(), 0xcc);
    assert_eq!(bus.inner.read8(bus.base + 20).unwrap(), 0xcc);
}
#[test]
fn aliased_aggregate_copy_uses_pre_write_snapshot() {
    for (offset, assignment) in [
        (0, "*p=*p"),
        (0, "var q=&Values.source;*q=*p"),
        (16, "var q=&Values.target;*q=*p"),
    ] {
        let source = format!(
            "package main\nvar Values:struct{{source:[3]u8;gap:[13]u8;target:[3]u8;tail:[45]u8}}\nfunc main(){{var p=&Values.source;{assignment};}}"
        );
        let (mut bus, fault) = run(&source, None);
        assert!(!fault);
        let all: Vec<_> = (0..3)
            .map(|offset| Access {
                write: false,
                offset,
                width: 1,
            })
            .chain((offset..offset + 3).map(|offset| Access {
                write: true,
                offset,
                width: 1,
            }))
            .collect();
        assert_eq!(bus.trace, all, "{assignment}");
        assert_eq!(bus.inner.read8(bus.base + offset).unwrap(), 11);
        assert_eq!(bus.inner.read8(bus.base + offset + 1).unwrap(), 0xcc);
        assert_eq!(
            bus.inner.read8(bus.base + offset + 2).unwrap(),
            1234u16 as u8
        );
        for failing_access in [1, 4] {
            let (bus, fault) = run(&source, Some(all[failing_access]));
            assert!(fault, "{assignment}");
            assert_eq!(bus.trace, all[..=failing_access], "{assignment}");
        }
    }
}
#[test]
fn bool_load_normalizes_and_bool_store_uses_one_byte() {
    let (mut bus, fault) = run(
        "package main\nfunc main(){unsafe {var p=536870912 as raw *bool;var q=536870928 as raw *bool;*q=*p;}}",
        None,
    );
    assert!(!fault);
    assert_eq!(
        bus.trace,
        vec![
            Access {
                write: false,
                offset: 0,
                width: 1
            },
            Access {
                write: true,
                offset: 16,
                width: 1
            }
        ]
    );
    assert_eq!(bus.inner.read8(BASE + 16).unwrap(), 1);
    assert_eq!(bus.inner.read8(BASE + 17).unwrap(), 0xcc);
}

#[test]
fn nested_array_order_raw_offset_wrap_and_alignment_fault() {
    let (_, fault) = run(
        "package main\nfunc main(){unsafe {var p=536870913 as raw *u16;var _=*p;}}",
        None,
    );
    assert!(fault);
    let (bus, fault) = run(
        "package main\nfunc main(){unsafe {var p=536870913 as raw *u8;var _=p[4294967295];}}",
        None,
    );
    assert!(!fault);
    assert_eq!(
        bus.trace,
        vec![Access {
            write: false,
            offset: 0,
            width: 1
        }]
    );
    let (bus, fault) = run(
        "package main\ntype S struct{a:u8;b:u16;c:u8;}\nvar Values:struct{source:[2]S;gap:[4]u8;target:[2]S;tail:[36]u8}\nfunc main(){var p=&Values.source;var q=&Values.target;*q=*p}",
        None,
    );
    assert!(!fault);
    let expected = [(0, 1), (2, 2), (4, 1), (6, 1), (8, 2), (10, 1)];
    let reads = expected.iter().map(|(o, w)| Access {
        write: false,
        offset: *o,
        width: *w,
    });
    let writes = expected.iter().map(|(o, w)| Access {
        write: true,
        offset: 16 + o,
        width: *w,
    });
    assert_eq!(bus.trace, reads.chain(writes).collect::<Vec<_>>());
}

#[test]
fn wide_copy_observes_two_word_accesses_and_partial_fault_effects() {
    let source = super::numeric_wide_tests::source("memory");
    let all = [(false, 0), (false, 4), (true, 16), (true, 20)].map(|(write, offset)| Access {
        write,
        offset,
        width: 4,
    });
    for (fault, count, low, high) in [
        (None, 4, 0x04d2cc0b, 0xcccccc16),
        (Some(all[1]), 2, 0xcccccccc, 0xcccccccc),
        (Some(all[3]), 4, 0x04d2cc0b, 0xcccccccc),
    ] {
        let (mut bus, stopped) = run(source, fault);
        assert_eq!(stopped, fault.is_some());
        assert_eq!(bus.trace, all[..count]);
        assert_eq!(bus.inner.read32(bus.base + 16).unwrap(), low);
        assert_eq!(bus.inner.read32(bus.base + 20).unwrap(), high);
    }
}
