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
fn fixed_bits_constant_operations_use_storage_width() {
    let declarations = "const Small: q16 = -0x1p-16\nconst Wide: q32 = -2147483648.0";
    for (expression, bits) in [
        ("Small & 0xffff", 0xffff),
        ("^Small", 0),
        ("Small << 63", 0x80000000),
        ("Small >> 63", 0xffffffff),
        ("Wide << 65", 0),
        ("Wide >> 96", 0xffffffff80000000),
        ("Wide ^ 0xffffffffffffffff", 0x7fffffffffffffff),
    ] {
        let actual = value(declarations, expression);
        assert!(
            matches!(actual.kind, hir::ExprKind::Fixed(actual) if actual == bits),
            "{expression}: {actual:?}",
        );
    }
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
fn local_aggregate_constants_share_one_static_per_declaration() {
    let result = compile(
        r#"package main
func calc(i: u32) -> u32 {
    const A = [2]u32{3, 5}
    const B = [2]u32{3, 5}
    var before = A[i]
    var read: func(u32) -> u32 = func(j: u32) -> u32 { return A[j]; }
    return before + A[i] + B[i] + read(i)
}
func main() { _ = calc(1); }
"#,
        None,
    )
    .unwrap();
    let statics = &result.mir.packages[0].statics;
    assert_eq!(statics.len(), 2, "{statics:#?}");
    assert_ne!(statics[0].symbol, statics[1].symbol);
    let (a, b) = if static_loads(&result.mir, "main.calc", &statics[0].symbol).len() == 2 {
        (&statics[0], &statics[1])
    } else {
        (&statics[1], &statics[0])
    };
    assert_eq!(static_loads(&result.mir, "main.calc", &a.symbol).len(), 2);
    assert_eq!(static_loads(&result.mir, "main.calc", &b.symbol).len(), 1);
    let lambda = result.mir.packages[0]
        .functions
        .iter()
        .find(|f| f.name.starts_with("main.\u{1f}lambda."))
        .unwrap();
    assert_eq!(static_loads(&result.mir, &lambda.name, &a.symbol).len(), 1);
    assert!(static_loads(&result.mir, &lambda.name, &b.symbol).is_empty());
}

#[test]
fn local_aggregate_constant_symbol_cannot_collide_with_package_constant() {
    let result = compile(
        "package main\nimport \"test/shared\"\nfunc calc()->u32 { return shared.Get(1) }\nfunc main() { _ = calc() }\n",
        Some(
            "package shared\nfunc Get(i:u32)->u32 {const T=[2]u32{1,2}; return T[i]+__ond_ro_1_43_44[i]}\nconst __ond_ro_1_43_44=[2]u32{10,20}",
        ),
    )
    .unwrap();
    assert_eq!(
        crate::memory_test_vm::execute(&result.mir, "main.calc", &[]).unwrap(),
        vec![22]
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
