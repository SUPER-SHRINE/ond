use crate::test_support::compile;

#[test]
fn raw_pointer_operations_require_the_lexical_unsafe_block() {
    for statement in [
        "_ = 1 as raw *u8",
        "_ = h.P as u32",
        "_ = *h.P",
        "*h.P = 10",
        "_ = h.P[0]",
        "h.P[0] = 5",
        "h.P[0]++",
        "unsafe {}; _ = *h.P",
        "asm {}",
    ] {
        let source = format!(
            "package main\ntype ByteAddress raw *u8\ntype Holder struct {{P: ByteAddress}}\nfunc check(h: Holder) {{{statement}}}\nfunc main() {{unsafe {{var h: Holder; check(h)}}}}\n"
        );
        let error = compile(&source, None).expect_err(statement);
        assert!(
            error.to_string().contains("requires an `unsafe` block"),
            "{statement}: {error}"
        );
    }
}

#[test]
fn raw_pointer_syntax_preserves_multiplication_using_the_raw_identifier() {
    compile(
        "package main\nfunc value() -> u32 {return 5}\nfunc main() {var a: [1]func() -> u32; var raw: u32; var i: u32; a[raw * i] = value; _ = a[raw * i]()}\n",
        None,
    )
    .unwrap();
    compile(
        r#"package main
type N struct {}
operator (self: N) * (other: N) -> u32 {return 0}
func value() -> u32 {return 7}
func main() {
    var a: [1]func() -> u32
    a[0] = value
    var raw: N
    var i: u32
    _ = a[raw * raw * i]()
    {
        var raw = &raw
        var p = &i
        _ = a[*raw * *raw * *p]()
    }
}
"#,
        None,
    )
    .unwrap();
}

#[test]
fn raw_pointer_types_in_calls_and_function_values() {
    compile(
        r#"package main
func address(x: u32) -> raw *u32 {unsafe {return x as raw *u32}}
func identity(x: raw *u32) -> raw *u32 {return x}
func legacyPointer(x: *raw *u32) -> *raw *u32 {return x}
func nestedPointer(x: raw *raw *u32) -> raw *raw *u32 {return x}
func arrayPointer(x: raw *[2]u32) -> raw *[2]u32 {return x}
func main() {
    var p: raw *u32 = address(0)
    var q: raw *u32 = identity(p)
    _ = q
    var legacy: func(*raw *u32) -> *raw *u32 = legacyPointer
    var nested: func(raw *raw *u32) -> raw *raw *u32 = nestedPointer
    var array: func(raw *[2]u32) -> raw *[2]u32 = arrayPointer
    _ = legacy
    _ = nested
    _ = array
}
"#,
        None,
    )
    .unwrap();
    let outside = "package main\nfunc drop(x: u32) {_ = x as raw *u32}\nfunc main() {}\n";
    let error = compile(outside, None).expect_err("raw cast outside unsafe in an unused function");
    assert!(error.to_string().contains("requires an `unsafe` block"));
}

#[test]
fn raw_pointer_pointee_and_cast_constraints_apply_in_unsafe() {
    for (statement, expected) in [
        ("_ = p as *u8", "invalid explicit type conversion"),
        ("_ = q as raw *u8", "invalid explicit type conversion"),
        ("_ = p as raw *u16", "invalid explicit type conversion"),
        ("_ = p as u64", "invalid explicit type conversion"),
        (
            "_ = (1 as i32) as raw *u8",
            "invalid explicit type conversion",
        ),
        ("_ = p[1 as i32]", "type mismatch"),
        ("_ = &*p", "cannot take the address"),
        ("_ = &p[0]", "cannot take the address"),
        ("_ = *wide", "scalar pointee"),
        ("_ = agg[0]", "scalar pointee"),
        ("_ = *pointer", "scalar pointee"),
    ] {
        let source = format!(
            "package main\nfunc check(p: raw *u8, q: *u8, wide: raw *u64, agg: raw *[2]u8, pointer: raw **u8) {{unsafe {{{statement}}}}}\nfunc main() {{}}\n"
        );
        let error = compile(&source, None).expect_err(statement);
        assert!(error.to_string().contains(expected), "{statement}: {error}");
    }
}
