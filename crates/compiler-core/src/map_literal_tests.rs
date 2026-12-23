use crate::test_support::{compile, reject, reject_at};

#[test]
fn map_literals_reject_invalid_entries_and_initializers() {
    for (decls, message, at) in [
        ("var Bad = map[u32]u32{1}", "entry requires a key", "1"),
        (
            "const Wrong: i32 = 2\nvar Bad = map[u32]u32{Wrong: 1}",
            "type mismatch",
            "Wrong",
        ),
        (
            "const Wrong: i32 = 2\nvar Bad = map[u32]u32{1: Wrong}",
            "type mismatch",
            "Wrong",
        ),
        (
            "const Bad = map[u32]u32{}",
            "requires a runtime value",
            "map[u32]u32{}",
        ),
        (
            "var Value: u32 = 1\nvar Bad = map[u32]u32{1: Value}",
            "requires a compile-time value",
            "Value",
        ),
        (
            "func key() -> u32 { return 1 }\nvar Bad = map[u32]u32{key(): 1}",
            "requires a compile-time value",
            "key()",
        ),
    ] {
        let source = format!("package main\n{decls}\nfunc main() {{}}\n");
        reject(&source, None, message, at);
    }
}

#[test]
fn map_literal_duplicate_checks_use_the_typed_constant_key() {
    let decls = "const Key: u32 = 2\ntype Pair struct { X: f32; Y: u32 }\nconst A = Pair{Y: 2}";
    for (expr, at) in [
        ("map[u32]u32{1 + 1: 3, k: 4, Key: 5}", "Key"),
        ("map[string]u32{\"a\" + \"b\": 1, \"ab\": 2}", "\"ab\""),
        ("map[f32]u32{0.0: 1, -0.0: 2}", "-0.0"),
        (
            "map[Pair]u32{A: 1, Pair{X: -0.0, Y: 2}: 2}",
            "Pair{X: -0.0, Y: 2}",
        ),
        ("false && len(map[u32]u32{1: 1, 1: 2}) == 0", "1: 2"),
    ] {
        let k = if expr.contains("k:") {
            "var k: u32; "
        } else {
            ""
        };
        let source = format!("package main\n{decls}\nfunc main() {{ {k}_ = {expr} }}\n");
        if at == "1: 2" {
            reject_at(&source, None, "duplicate constant key", "1", 2);
        } else {
            reject(&source, None, "duplicate constant key", at);
        }
    }
}

#[test]
fn map_literal_duplicate_checks_respect_short_circuit_constant_values() {
    let key = "true || ((0 as q16) == 999999.0)";
    let key_span = key.trim_end_matches(')');
    let literal = format!("map[bool]u32{{true: 1, {key}: 2}}");
    for (source, at) in [
        (format!("func main() {{ _ = {literal} }}"), key_span),
        (
            format!("func main() {{ _ = true || len({literal}) == 0 }}"),
            key_span,
        ),
        (format!("var Value = {literal}\nfunc main() {{}}"), key_span),
        (
            format!("const K = {key}\nvar Value = map[bool]u32{{true: 1, K: 2}}\nfunc main() {{}}"),
            "K",
        ),
    ] {
        reject(
            &format!("package main\n{source}\n"),
            None,
            "duplicate constant key",
            at,
        );
    }
    compile(
        "package main\nfunc main() { _ = true || len(map[q16]u32{0: 1, 999999.0: 2}) == 1 }\n",
        None,
    )
    .unwrap();
}

#[test]
fn map_literal_keys_evaluate_string_operations_on_aggregate_constants() {
    let decls = "type Parts struct { Label: string }\nconst P = Parts{Label: \"x\"}\nconst Q = [1]string{\"x\"}";
    for (expr, at) in [
        ("map[u32]u32{1: 1, len(P.Label): 2}", "len(P.Label)"),
        ("map[u32]u32{1: 1, len(Q[0]): 2}", "len(Q[0])"),
        (
            "true || len(map[string]u32{\"x\": 1, P.Label[0:1]: 2}) == 0",
            "P.Label[0:1]",
        ),
    ] {
        let source = format!("package main\n{decls}\nfunc main() {{ _ = {expr} }}\n");
        reject(&source, None, "duplicate constant key", at);
    }
    let source = format!(
        "package main\n{decls}\nfunc main() {{ var p = P; _ = map[u32]u32{{1: 1, len(p.Label): 2}} }}\n"
    );
    compile(&source, None).unwrap();
}

#[test]
fn map_literal_values_short_circuit_on_const_aggregate_members() {
    let source = |skip: bool| {
        format!(
            "package main\ntype Flags struct {{ Skip: bool }}\nconst F = Flags{{Skip: {skip}}}\nfunc main() {{ _ = F.Skip || len(map[q16]u32{{999999.0: 1}}) == 0 }}\n"
        )
    };
    compile(&source(true), None).unwrap();
    reject(
        &source(false),
        None,
        "fixed-point value out of range",
        "999999.0",
    );
}

#[test]
fn map_literal_detects_duplicate_converted_nil_references() {
    let decls = "type Key *u32\nconst N: *u32 = nil";
    let source = format!(
        "package main\n{decls}\nfunc main() {{ _ = map[Key]u32{{nil: 1, N as Key: 2}} }}\n"
    );
    reject(&source, None, "duplicate constant key", "N as Key");
    let source = format!(
        "package main\n{decls}\nfunc main() {{ var p = N; var value: u32; _ = map[Key]u32{{nil: 1, p as Key: 2, (&value) as Key: 3}} }}\n"
    );
    compile(&source, None).unwrap();
}
