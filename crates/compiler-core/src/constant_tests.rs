//! Source-to-MIR regression tests for mandatory constant evaluation.
use crate::{ir::hir, mir, test_support::compile};

fn static_loads<'a>(
    project: &'a mir::Project,
    function: &str,
    symbol: &str,
) -> Vec<&'a [mir::Projection]> {
    project
        .packages
        .iter()
        .flat_map(|package| &package.functions)
        .filter(|item| item.name == function)
        .flat_map(|item| &item.blocks)
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match &instruction.kind {
            mir::InstructionKind::Load {
                place:
                    mir::Place {
                        base: mir::PlaceBase::Static { symbol: loaded, .. },
                        projections,
                        ..
                    },
                ..
            } if loaded == symbol => Some(projections.as_slice()),
            _ => None,
        })
        .collect()
}

#[test]
fn string_literals_always_have_builtin_string_type() {
    let declarations = "package main\ntype Address string\nfunc main() {}\n";
    let source = format!("{declarations}var address:Address=\"a\"\n");
    crate::test_support::reject(
        &source,
        None,
        "expected `main.Address`, found `string`",
        "\"a\"",
    );
    compile(
        &format!("{declarations}var AddressValue:Address=\"a\" as Address\n"),
        None,
    )
    .unwrap();
}

fn value(declarations: &str, expression: &str) -> hir::Expr {
    let result = compile(
        &format!("package main\n{declarations}\nconst Result = {expression}\nfunc main() {{}}\n"),
        None,
    )
    .unwrap();
    result
        .hir
        .packages
        .iter()
        .flat_map(|p| &p.items)
        .find_map(|item| match item {
            hir::Item::Const(item) if item.names.iter().any(|name| name == "Result") => {
                Some(item.values[0].clone())
            }
            _ => None,
        })
        .unwrap()
}

fn integer(declarations: &str, expression: &str, expected: u64) {
    assert!(
        matches!(value(declarations, expression).kind, hir::ExprKind::Integer(actual) if actual == expected)
    );
}

#[test]
fn exact_integer_intermediates_are_not_limited_to_i128() {
    let product = std::iter::repeat_n("2000000000", 6)
        .collect::<Vec<_>>()
        .join(" * ");
    integer("", &format!("({product}) / ({product})"), 1);
    integer("const X: u8 = (250 + 10) - 10", "X", 250);
    integer("", "(-2147483648) % -1", 0);
}

#[test]
fn shifts_use_lhs_width_and_exact_left_shift() {
    integer("const X: u8 = 1 << 8", "X", 1);
    integer("const X: u16 = 3 << 33", "X", 6);
    integer("const X: i8 = -8 >> 9", "X", (-4i64) as u64);
    integer("", "1 << 4294967295 >> 31", 1);
}

#[test]
fn nested_aggregate_constants_and_implicit_zeros() {
    let declarations = "type S struct { xs: [3]u8; label: string; p: *u8; }\nconst A = S{xs: [3]u8{1: 5 + 2}, label: \"abc\"}";
    integer(declarations, "A.xs[1]", 7);
    integer(declarations, "A.xs[0]", 0);
    integer(declarations, "len(A.label)", 3);
    integer(declarations, "A.label[2]", 99);
    assert!(matches!(
        value(declarations, "A.p").kind,
        hir::ExprKind::Nil
    ));
    assert!(matches!(
        value(declarations, "A.p == nil").kind,
        hir::ExprKind::Bool(true)
    ));
    integer(
        "const Huge = [4294967295]u8{4294967294 as u32: 42}",
        "Huge[4294967294 as u32]",
        42,
    );
    integer(
        "const Keys = [1]i32{2}\nconst A = [3]u8{Keys[0]: 9}",
        "A[2]",
        9,
    );
}

#[test]
fn aggregate_constants_reach_mir_as_independent_values() {
    let result = compile(
        r#"package main
type S struct { x: i32; }
const C = [2]S{S{x: 7}}
func main() { _ = result() }
func result() -> i32 {
    var a = C
    a[0].x = 9
    var b = C
    return b[0].x
}
"#,
        None,
    )
    .unwrap();
    let loads = static_loads(&result.mir, "main.result", "main.C");
    assert_eq!(
        loads
            .iter()
            .filter(|projections| projections.is_empty())
            .count(),
        2
    );
    assert_eq!(
        crate::memory_test_vm::execute(&result.mir, "main.result", &[]).unwrap(),
        vec![7]
    );
}

#[test]
fn dynamic_reads_keep_const_aggregate_static_storage() {
    let result = compile(
        r#"package main
type S struct { xs: [4]u32; }
const T = S{xs: [4]u32{1, 2, 3, 4}}
func calc(i: u32) -> u32 { return T.xs[i]; }
func main() { _ = calc(2); }
"#,
        None,
    )
    .unwrap();
    let loads = static_loads(&result.mir, "main.calc", "main.T");
    assert!(loads.iter().any(|projections| matches!(
        *projections,
        [mir::Projection::Field { .. }, mir::Projection::Index { .. }]
    )));
    assert_eq!(
        crate::memory_test_vm::execute(&result.mir, "main.calc", &[2]).unwrap(),
        vec![3]
    );
}

#[test]
fn casts_and_indices_emit_the_checked_exact_result() {
    let result = compile("package main\nfunc main() {_ = result }\nfunc result() -> i32 { var a = [2]i32{4, 7}; var x = ((2000000000 * 2) / 2000000000) as i32; return a[((2000000000 * 2) / 2000000000) - 1] + x; }\n", None).unwrap();
    assert_eq!(
        crate::memory_test_vm::execute(&result.mir, "main.result", &[]).unwrap(),
        vec![9]
    );
}

#[test]
fn invalid_constants_produce_source_diagnostics() {
    for declaration in [
        "const X: u8 = 128 << 1",
        "const X = 1 << (4294967295 + 1)",
        "const X = 1 / 0",
        "const X = (-2147483648) / -1",
        "const X = [1]u8{250 + 6}",
        "const X = false && f()",
        "const X = [1]bool{f()}",
        "const X = &[1]u8{}",
        "const X: *u8 = 1 as *u8",
        "const X = nil",
    ] {
        let error = compile(&format!("package main\n{declaration}\nfunc f() -> bool {{ return true; }}\nfunc main() {{}}\n"), None).unwrap_err();
        assert!(!error.diagnostics().is_empty(), "{declaration}");
        assert!(
            !format!("{error:?}").contains("internal MIR"),
            "{declaration}: {error:?}"
        );
    }
}

#[test]
fn float_operations_keep_binary32_and_canonical_nan() {
    assert!(matches!(
        value("", "16777216.0 + 1.0 - 16777216.0").kind,
        hir::ExprKind::Float32(0)
    ));
    assert!(matches!(
        value("", "-(0.0 / 0.0)").kind,
        hir::ExprKind::Float32(0x7fc00000)
    ));
    assert!(matches!(
        value("", "-0.0").kind,
        hir::ExprKind::Float32(0x80000000)
    ));
    assert!(matches!(
        value("", "1.0 / 0.0").kind,
        hir::ExprKind::Float32(0x7f800000)
    ));
}
