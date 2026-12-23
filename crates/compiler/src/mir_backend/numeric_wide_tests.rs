//! 数値型の適合case。sourceと表は規範文書から読み込む。
use super::tests::{Fixture, execute_steps, machine};
use crate::linker::{LinkPlan, LinkedImage, link_objects_with_debug};
use crate::test_support::{compile_image, startup_object};
use kagura::{Bus, FaultCode};
use std::sync::LazyLock;

const CASES_MARKDOWN: &str =
    include_str!("../../../../specs/ond/conformance/cases/numeric-wide.md");
static CASES: LazyLock<String> = LazyLock::new(|| normalize_cases(CASES_MARKDOWN));
const EXIT: u32 = 0xffff8040;
const OUTPUT: u32 = 0xffff8050;
const STEP_LIMIT: usize = 2_000_000;

fn normalize_cases(cases: &str) -> String {
    cases.replace("\r\n", "\n")
}

fn case<'a>(cases: &'a str, name: &str) -> &'a str {
    cases
        .split_once(&format!("\n## WIDE.{name}\n"))
        .unwrap_or_else(|| panic!("missing WIDE.{name}"))
        .1
        .split("\n## WIDE.")
        .next()
        .unwrap()
}

pub(super) fn source(name: &str) -> &str {
    case_source(case(&CASES, name))
}

fn case_source(section: &str) -> &str {
    let (_, block) = section.split_once("\n```ond\n").unwrap();
    let (source, _) = block.split_once("```").unwrap();
    source
}

fn tables(section: &str) -> impl Iterator<Item = (&str, &str)> {
    section.lines().filter_map(|line| {
        let (input, tail) = line.strip_prefix("| `")?.split_once("` | ")?;
        let (want, _) = tail.split_once(" |")?;
        Some((input, want.trim_matches('`')))
    })
}

fn image(name: &str) -> LinkedImage {
    let fixture = Fixture::new(source(name));
    compile_image(&fixture.0).unwrap_or_else(|e| panic!("WIDE.{name}: {e:?}"))
}

fn assert_numeric_fault(source: &str, expected: &str) {
    let fixture_source = if source.starts_with("package main\n") {
        source.to_string()
    } else {
        format!("package main\n{source}")
    };
    let fixture = Fixture::new(&fixture_source);
    let compiled = crate::pipeline::compile_project(&fixture.0).unwrap();
    let mut objects = vec![startup_object(&[], "main.main")];
    objects.extend(compiled.objects);
    let linked = link_objects_with_debug(
        &objects,
        &compiled.debug_objects,
        &LinkPlan {
            read_only: None,
            memory_base: 0x1000,
            memory_size: 0x10000,
            stack_size: 0x2000,
            entry_symbol: "__ond.entry".into(),
            heap_base_symbol: "__ond_heap_base".into(),
            stack_bottom_symbol: "__ond_stack_bottom".into(),
        },
    )
    .unwrap();
    let (mut cpu, mut bus, _) = machine(&linked.image);
    let fault = (0..STEP_LIMIT)
        .find_map(|_| cpu.step(&mut bus).err())
        .expect("expected numerical fault");
    assert_eq!(fault.code(), FaultCode::InvalidInstruction);
    let pc = fault.faulting_pc();
    assert!(
        linked.debug.ranges.iter().any(|range| {
            range.start <= pc && pc < range.end && format!("{:?}", range.operation) == expected
        }),
        "expected {expected} at {pc:#x}: {source}"
    );
    assert_eq!(bus.read32(OUTPUT).unwrap(), 1, "{source}");
    assert_eq!(bus.read32(EXIT).unwrap(), 0xdeadbeef, "{source}");
}

#[test]
fn wide_case_inputs_are_available() {
    let crlf = CASES.replace('\n', "\r\n");
    let normalized = normalize_cases(&crlf);
    for name in [
        "integer",
        "float",
        "fixed",
        "fixed-bits",
        "fault",
        "reject",
        "abi",
        "memory",
        "retention",
    ] {
        let input = source(name);
        let crlf_case = case(&normalized, name);
        assert_eq!(case_source(crlf_case), input, "{name}");
        assert!(tables(crlf_case).eq(tables(case(&CASES, name))), "{name}");
        assert!(input.starts_with("package main\n"), "{name}");
        assert!(input.contains("func main()"), "{name}");
        let _ = ond_compiler_core::parse_source_file(crate::source::FileId(0), input)
            .unwrap_or_else(|error| panic!("WIDE.{name}: {error:?}"));
    }
    assert_eq!(tables(case(&CASES, "fault")).count(), 8);
    assert_eq!(tables(case(&CASES, "reject")).count(), 15);
}

#[test]
fn wide_retention_preserves_f32_rounding_and_escaped_storage() {
    assert_eq!(execute_steps(&image("retention"), STEP_LIMIT), 0);
}

#[test]
fn wide_integer_wrap_shifts_and_casts() {
    assert_eq!(execute_steps(&image("integer"), STEP_LIMIT), 1);
}

#[test]
fn wide_binary64_rounding_and_casts() {
    assert_eq!(execute_steps(&image("float"), STEP_LIMIT), 1);
}

#[test]
fn wide_fixed_rounding_remainder_and_casts() {
    assert_eq!(execute_steps(&image("fixed"), STEP_LIMIT), 1);
}

#[test]
fn fixed_bits_preserve_storage_and_execute_masks_and_shifts() {
    assert_eq!(execute_steps(&image("fixed-bits"), STEP_LIMIT), 1);
}

#[test]
fn wide_numeric_faults_keep_committed_output() {
    for (operation, expected) in tables(case(&CASES, "fault")) {
        let source = source("fault").replace("OPERATION", operation);
        assert_numeric_fault(&source, expected);
    }
}

#[test]
fn wide_numeric_and_fixed_bits_rejections_require_recognized_types() {
    let source = source("reject");
    Fixture::new(source).core();
    for (declaration, cause) in tables(case(&CASES, "reject")) {
        let invalid = source.replace("// DECLARATION", declaration);
        let fixture = Fixture::new(&invalid);
        let error = ond_compiler_core::compile_project(&fixture.0)
            .expect_err(&format!("{cause}: {declaration}"));
        let start = invalid.rfind(declaration).unwrap();
        assert!(
            error.diagnostics().iter().any(|diagnostic| {
                let span = diagnostic.primary.span;
                !span.is_synthetic() && start <= span.start && span.end <= start + declaration.len()
            }),
            "{cause}: {declaration}: {error:?}"
        );
    }
}

#[test]
fn wide_abi_observes_whole_argument_spill_and_both_return_paths() {
    let image = image("abi");
    let (mut cpu, mut bus, top) = machine(&image);
    let split = image.symbols["main.split"];
    let memory = image.symbols["main.memory"];
    let mut split_return = None;
    let mut memory_return = None;
    let mut seen = [false; 4];

    for _ in 0..STEP_LIMIT {
        let pc = cpu.pc();
        if pc == split {
            assert_eq!(
                (1..=5).map(|r| cpu.reg(r)).collect::<Vec<_>>(),
                [1, 2, 3, 4, 5]
            );
            let cfa = cpu.reg(14);
            assert_eq!(bus.read32(cfa).unwrap(), 0x55667788);
            assert_eq!(bus.read32(cfa + 4).unwrap(), 0x11223344);
            assert_eq!(bus.read32(cfa + 8).unwrap(), 9);
            split_return = Some(cpu.reg(15));
            seen[0] = true;
        } else if split_return == Some(pc) {
            assert_eq!(
                (1..=4).map(|r| cpu.reg(r)).collect::<Vec<_>>(),
                [0x55667788, 0x11223344, 9, 15]
            );
            split_return = None;
            seen[1] = true;
        } else if pc == memory {
            assert_eq!(cpu.reg(2), 0x55667788);
            assert_eq!(cpu.reg(3), 0x11223344);
            memory_return = Some((cpu.reg(15), cpu.reg(1)));
            seen[2] = true;
        } else if let Some((_, area)) = memory_return.filter(|(resume, _)| *resume == pc) {
            let words = (0..5)
                .map(|i| bus.read32(area + 4 * i).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(words, [0x55667788, 0x11223344, 0, 0x3ff00000, 0x00020000]);
            memory_return = None;
            seen[3] = true;
        }

        cpu.step(&mut bus).unwrap();
        if bus.read32(EXIT).unwrap() != 0xdeadbeef {
            assert_eq!(seen, [true; 4]);
            let layout = image.symbols["main.Layout"];
            assert_eq!(bus.read32(layout + 4).unwrap(), 0);
            assert_eq!(bus.read32(layout + 8).unwrap(), 0x3ff00000);
            assert_eq!(bus.read32(EXIT).unwrap(), 0);
            assert_eq!(bus.read32(OUTPUT).unwrap(), 1);
            assert_eq!(cpu.reg(14), top);
            for r in 7..=11 {
                assert_eq!(cpu.reg(r), 0xabcd0000 + r as u32);
            }
            return;
        }
    }
    panic!("WIDE.abi: CPU step limit");
}

#[test]
fn f32_chain_kagura_instruction_budget() {
    let (mut cpu, mut bus, _) = machine(&image("retention"));
    let mut reads = 0;
    let mut writes = 0;
    for instructions in 1..=STEP_LIMIT {
        match bus.read32(cpu.pc()).unwrap() >> 28 {
            4 | 5 | 7 => reads += 1,
            8 | 9 | 11 => writes += 1,
            _ => {}
        }
        cpu.step(&mut bus).unwrap();
        if bus.read32(EXIT).unwrap() != 0xdeadbeef {
            assert_eq!(bus.read32(OUTPUT).unwrap(), 0);
            // Baseline on the original lowering with the same image input.
            assert!(
                instructions < 5056 && reads < 676 && writes < 593,
                "retired: {instructions}, data loads: {reads}, data stores: {writes}"
            );
            return;
        }
    }
    panic!("f32 chain did not finish");
}

fn binary_vectors(ty: &str, op: &str, vectors: &[(u64, u64)], expected: impl Fn(u64, u64) -> u64) {
    let source = format!(
        "package main\nvar InputA: {ty}\nvar InputB: {ty}\nvar Output: {ty}\nfunc main() {{ Output = InputA {op} InputB }}"
    );
    let fixture = Fixture::new(&source);
    let image = compile_image(&fixture.0).unwrap();
    for &(a, b) in vectors {
        let (mut cpu, mut bus, _) = machine(&image);
        for (symbol, bits) in [("main.InputA", a), ("main.InputB", b)] {
            let address = image.symbols[symbol];
            bus.write32(address, bits as u32).unwrap();
            bus.write32(address + 4, (bits >> 32) as u32).unwrap();
        }
        let finished = (0..STEP_LIMIT).any(|_| {
            cpu.step(&mut bus).unwrap();
            bus.read32(EXIT).unwrap() != 0xdeadbeef
        });
        assert!(finished, "{ty} {a:x} {op} {b:x}");
        let address = image.symbols["main.Output"];
        let actual = u64::from(bus.read32(address).unwrap())
            | (u64::from(bus.read32(address + 4).unwrap()) << 32);
        assert_eq!(actual, expected(a, b), "{ty} {a:016x} {op} {b:016x}");
    }
}

fn fixed16_vectors(op: &str, vectors: &[(i32, i32)], expected: impl Fn(i32, i32) -> u32) {
    let source = format!(
        "package main\nvar InputA:q16\nvar InputB:q16\n\
         func bits(value:q16)->u32{{var result:u32;unsafe{{asm (r1 <- value,r2 -> result) {{ ADD r2,r1,r0,0 }}}};return result}}\n\
         func main(){{unsafe{{*(4294934608 as u32 as raw *u32)=bits(InputA {op} InputB)}}}}"
    );
    let fixture = Fixture::new(&source);
    let image = compile_image(&fixture.0).unwrap_or_else(|e| panic!("q16 {op}: {e:?}"));
    for &(a, b) in vectors {
        let (mut cpu, mut bus, _) = machine(&image);
        bus.write32(image.symbols["main.InputA"], a as u32).unwrap();
        bus.write32(image.symbols["main.InputB"], b as u32).unwrap();
        let finished = (0..STEP_LIMIT).any(|_| {
            cpu.step(&mut bus).unwrap();
            bus.read32(EXIT).unwrap() != 0xdeadbeef
        });
        assert!(finished, "q16 {a:#010x} {op} {b:#010x}");
        assert_eq!(
            bus.read32(OUTPUT).unwrap(),
            expected(a, b),
            "q16 {a:#010x} {op} {b:#010x}"
        );
    }
}

fn q16_division_expected(a: i32, b: i32) -> u32 {
    let numerator = i128::from(a) * 65536;
    let divisor = i128::from(b);
    let negative = (numerator < 0) != (divisor < 0);
    let (n, d) = (numerator.abs(), divisor.abs());
    let quotient = n / d;
    let remainder = n % d;
    let rounded = quotient
        + i128::from(
            remainder > d - remainder || (remainder == d - remainder && quotient & 1 != 0),
        );
    let result = if negative { -rounded } else { rounded };
    result as i32 as u32
}

#[test]
fn fixed_direct_lowering_keeps_exact_results_for_constants_and_ties() {
    super::tests::run(
        r#"func bits16(value:q16)->u32 { var b:u32; unsafe { asm (r1 <- value, r2 -> b) { ADD r2,r1,r0,0 } }; return b }
func product(a:q16,b:q16)->q16 { return a*b }
func scaleRight(a:q16)->q16 { return a*1024 }
func scaleLeft(a:q16)->q16 { return 3*a }
func divide16(a:q16)->q16 { return a/2 }
func remainder16(a:q16)->q16 { return a%1 }
func divide32(a:q32)->q32 { return a/65536 }
func remainder32(a:q32)->q32 { return a%1 }
func check()->u32 {
    if bits16(product(0x3p-16,0.5)) != 2 || bits16(product(-0x3p-16,0.5)) != 0xfffffffe { return 0 }
    if bits16(product(0x1p-16,0.5)) != 0 || bits16(product(-0x1p-16,0.5)) != 0 { return 0 }
    if bits16(scaleRight(0x1p-16)) != 1024 || bits16(scaleLeft(0x1p-16)) != 3 { return 0 }
    if bits16(divide16(0x3p-16)) != 2 || bits16(divide16(-0x3p-16)) != 0xfffffffe { return 0 }
    if bits16(remainder16(1.5)) != 0x8000 || bits16(remainder16(-1.5)) != 0xffff8000 { return 0 }
    if divide32(0x3p-17) != 0x2p-32 || divide32(-0x3p-17) != -0x2p-32 { return 0 }
    if remainder32(1.5) != 0.5 || remainder32(-1.5) != -0.5 { return 0 }
    return 1
}"#,
        "check()",
        1,
    );
}

#[test]
fn q16_arithmetic_fast_paths_do_not_link_u64_fixed_helpers() {
    let fixture = Fixture::new(
        "package main\n\
         func add(a:q16,b:q16)->q16{return a+b}\n\
         func subtract(a:q16,b:q16)->q16{return a-b}\n\
         func multiply(a:q16,b:q16)->q16{return a*b}\n\
         func scale(a:q16)->q16{return a*3}\n\
         func divide(a:q16)->q16{return a/2}\n\
         func remainder(a:q16)->q16{return a%1}\n\
         func integer(a:q16)->i32{return a as i32}\n\
         func main(){_=add(0,0);_=subtract(0,0);_=multiply(0,0);\
         _=scale(0);_=divide(0);_=remainder(0);_=integer(0)}",
    );
    let image = compile_image(&fixture.0).unwrap();
    for helper in ["__ond_fixed", "__ond_mul64", "__ond_irem64"] {
        assert!(
            image.symbols.keys().all(|symbol| !symbol.ends_with(helper)),
            "unexpected runtime helper {helper}"
        );
    }
}

#[test]
fn q16_division_uses_exact_signed_rounding_for_dynamic_divisors() {
    let vectors = [
        (1, 131072),
        (3, 131072),
        (-1, 131072),
        (-3, 131072),
        (3, -131072),
        (i32::MIN, 0x7fff0000),
        (0x7fff0000, i32::MIN),
        (i32::MIN, 65536),
        (0x7fff0000, 65536),
    ];
    fixed16_vectors("/", &vectors, q16_division_expected);
}

#[test]
fn q16_remainder_uses_32_bit_signed_runtime_helper() {
    let vectors = [
        (i32::MIN, -1),
        (i32::MIN, i32::MAX),
        (-1, 3),
        (i32::MAX, -7),
        (-123456789, 97),
    ];
    fixed16_vectors("%", &vectors, |a, b| {
        (i64::from(a) % i64::from(b)) as i32 as u32
    });
}

#[test]
fn fixed_direct_arithmetic_faults_report_fixed_point_overflow() {
    let cases = [
        (
            "func calc(a:q16,b:q16)->q16{return a-b}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(-32768,1)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q16,b:q16)->q16{return a*b}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(16384,2)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q32,b:q32)->q32{return a+b}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(-2147483648,-1)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q16)->q16{return -a}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(-32768)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q32)->q32{return -a}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(-2147483648)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q16,b:q16)->q16{return a/b}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(32767,0x1p-16)}",
            "FixedPointOverflow",
        ),
        (
            "func calc(a:q16)->u32{return a as u32}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(-1)}",
            "InvalidConversion",
        ),
        (
            "func calc(a:i32)->q16{return a as q16}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(32768)}",
            "InvalidConversion",
        ),
        (
            "func calc(a:q32)->q16{return a as q16}\nfunc main(){unsafe{*(4294934608 as u32 as raw *u32)=1};_=calc(32768)}",
            "InvalidConversion",
        ),
    ];
    for (source, expected) in cases {
        assert_numeric_fault(source, expected);
    }
}

#[test]
fn fixed_casts_truncate_toward_zero_before_unsigned_checks() {
    super::tests::run(
        "func from16(v:q16)->u32{return v as u32}\n\
         func from32(v:q32)->u32{return v as u32}\n\
         func from16i(v:q16)->i32{return v as i32}\n\
         func from32i(v:q32)->i32{return v as i32}\n\
         func to16(v:i32)->q16{return v as q16}\n\
         func bits(v:q16)->u32{var b:u32;unsafe{asm (r1 <- v,r2 -> b) { ADD r2,r1,r0,0 }};return b}",
        "from16(-0.5)+from32(-0.5)+from16i(-0.5) as u32+from32i(-0.5) as u32+bits(to16(-32768)) as u32",
        0x80000000,
    );
}

#[test]
fn wide_binary64_cpu_vectors_match_independent_ieee_results() {
    let specials = [
        0,
        1,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
        1.0f64.to_bits(),
        2.0f64.to_bits(),
        (-0.0f64).to_bits(),
        (-1.0f64).to_bits(),
        f64::MAX.to_bits(),
        f64::INFINITY.to_bits(),
        f64::NEG_INFINITY.to_bits(),
        0x7ff0_0000_0000_0001,
    ];
    let mut vectors = specials
        .iter()
        .zip(specials.iter().rev())
        .map(|(&a, &b)| (a, b))
        .collect::<Vec<_>>();
    let mut seed = 19079u64;
    for _ in 0..40 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = seed;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        vectors.push((a, seed));
    }
    for op in ["+", "-", "*", "/"] {
        binary_vectors("f64", op, &vectors, |a, b| {
            let (a, b) = (f64::from_bits(a), f64::from_bits(b));
            let result = match op {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                _ => unreachable!(),
            };
            if result.is_nan() {
                0x7ff8_0000_0000_0000
            } else {
                result.to_bits()
            }
        });
    }
}

#[test]
fn wide_fixed_cpu_multiply_divide_and_remainder_match_exact_values() {
    let vectors = [
        (1, 0x8000_0000),
        (3, 0x8000_0000),
        ((-3i64) as u64, 0x8000_0000),
        (1 << 50, 11 << 30),
        (0xaaaaaaaa, 0x333333333),
        (0xffffffff, -0x77777777i64 as u64),
        (0x7fffffffffffffffu64, 0x1_0000_0000),
    ];
    for op in ["*", "/", "%"] {
        binary_vectors("q32", op, &vectors, |a, b| {
            let a = i128::from(a as i64);
            let b = i128::from(b as i64);
            let (numerator, divisor) = match op {
                "*" => (a * b, 1 << 32),
                "/" => (a << 32, b),
                "%" => return (a % b) as u64,
                _ => unreachable!(),
            };
            let (n, d) = (numerator.abs(), divisor.abs());
            let truncated = n / d;
            let remainder = n % d;
            let magnitude = truncated
                + i128::from(remainder * 2 > d || (remainder * 2 == d && truncated % 2 == 1));
            (magnitude * numerator.signum() * divisor.signum()) as u64
        });
    }
}

#[test]
fn wide_casts_to_binary32_round_once_in_constants_and_at_runtime() {
    super::tests::run(
        r#"func bits(value:f32)->u32 { var b:u32; unsafe { asm (r1 <- value, r2 -> b) { ADD r2,r1,r0,0 } }; return b }
const FromInt:f32 = (9223372586610589697 as u64) as f32
const FromFixed:f32 = (1073741888.00000000023283064365386962890625 as q32) as f32
func check(a:u64,b:q32)->u32 {
    if bits(FromInt) != 0x5f000001 || bits(a as f32) != 0x5f000001 { return 0 }
    if bits(FromFixed) != 0x4e800001 || bits(b as f32) != 0x4e800001 { return 0 }
    return 1
}"#,
        "check(9223372586610589697,1073741888.00000000023283064365386962890625)",
        1,
    );
}

#[test]
fn signed_fixed_literal_respects_custom_unary_operator() {
    super::tests::run(
        r#"type Amount q16
operator (amount:Amount) -() -> Amount { return 42 }
func check() -> u32 { var x:Amount = -1.5; return x as u32 }"#,
        "check()",
        42,
    );
}

#[test]
fn wide_type_layout_checks_unused_array_and_pointer_element() {
    for declaration in ["type Excess [536870912]u64", "type Excess *[536870912]q32"] {
        let fixture = Fixture::new(&format!("package main\n{declaration}\nfunc main() {{}}"));
        let error = ond_compiler_core::compile_project(&fixture.0).unwrap_err();
        assert!(
            error.to_string().contains("array layout overflow"),
            "{error:?}"
        );
    }
}

#[test]
fn wide_integer_cpu_product_quotient_and_remainder_match_host_integers() {
    let mut vectors = vec![
        (0, 1),
        (u64::MAX, 0xffff_ffff),
        (u64::MAX, 0x1_0000_0001),
        (i64::MIN as u64, 1),
        (i64::MIN as u64, 3),
        (i64::MIN as u64, i64::MAX as u64),
        (-1234567891234i64 as u64, -9i64 as u64),
    ];
    let mut seed = 59135u64;
    for index in 0..30 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = seed;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        vectors.push((a, (seed >> index) | 1));
    }
    for op in ["*", "/", "%"] {
        binary_vectors("u64", op, &vectors, |a, b| match op {
            "*" => a.wrapping_mul(b),
            "/" => a / b,
            "%" => a % b,
            _ => unreachable!(),
        });
        binary_vectors("i64", op, &vectors, |a, b| {
            let (a, b) = (a as i64, b as i64);
            (match op {
                "*" => a.wrapping_mul(b),
                "/" => a / b,
                "%" => a % b,
                _ => unreachable!(),
            }) as u64
        });
    }
}

#[test]
fn wide_mir_rejects_lost_checked_effects() {
    use ond_compiler_core::mir::{BinaryOp, CastBehavior, InstructionKind, OverflowBehavior};
    let fixture = Fixture::new(
        "package main\nfunc Add(a:q32,b:q32)->q32{return a+b}\n\
         func Int(v:f64)->u64{return v as u64}\n\
         func Narrow(v:f64)->f32{return v as f32}\n\
         func Fixed(v:f64)->q16{return v as q16}\nfunc main(){}",
    );
    let project = fixture.core();
    for name in ["main.Add", "main.Int", "main.Narrow", "main.Fixed"] {
        let mut mutated = project.clone();
        let f = mutated.packages[0]
            .functions
            .iter_mut()
            .find(|function| function.name == name)
            .unwrap();
        let mut changed = false;
        for instruction in f
            .blocks
            .iter_mut()
            .flat_map(|block| &mut block.instructions)
        {
            match &mut instruction.kind {
                InstructionKind::Binary {
                    op: BinaryOp::Add,
                    overflow,
                    ..
                } => {
                    assert_eq!(*overflow, OverflowBehavior::Checked);
                    *overflow = OverflowBehavior::Wrap;
                    changed = true;
                }
                InstructionKind::Cast { behavior, .. } => {
                    assert_eq!(*behavior, CastBehavior::Checked);
                    *behavior = CastBehavior::Infallible;
                    changed = true;
                }
                _ => {}
            }
        }
        assert!(changed, "{name}");
        assert!(
            ond_compiler_core::mir::validate_project(&mutated).is_err(),
            "{name}"
        );
    }
}
