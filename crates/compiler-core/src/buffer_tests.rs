use crate::test_support::compile;

#[test]
fn buffer_static_conformance() {
    let cases = include_str!("../../../specs/ond/conformance/cases/buffer.md");
    for (id, cause, offending) in [
        ("binding-buffer", "builtin type name", "buffer"),
        ("binding-alloc", "builtin name", "alloc"),
        ("binding-free", "builtin name", "free"),
        ("alloc-arity", "alloc expects one argument", "alloc()"),
        ("free-arity", "free expects one argument", "free()"),
        ("alloc-type", "expected `u32`", "n"),
        ("free-type", "expected `buffer`", "n"),
        ("free-result", "free returns no value", "free(alloc(1))"),
        ("nil", "nil requires a pointer or function type", "nil"),
        ("compare", "invalid binary operand type", "b == b"),
        (
            "map-key",
            "map key requires built-in value equality",
            "map[buffer]u32",
        ),
        ("index-type", "expected `u32`", "i"),
        (
            "address-byte",
            "cannot take the address of a buffer element",
            "b[0]",
        ),
        ("cap", "slice type required", "b"),
        ("append", "slice type required", "b"),
        ("slice", "slice type required", "b"),
        ("slice-conversion", "invalid explicit type conversion", "b"),
        (
            "iteration",
            "iteration requires an array, slice, or map",
            "b",
        ),
        ("raw-outside-unsafe", "requires an `unsafe` block", "b"),
        ("raw-operand", "invalid explicit type conversion", "b"),
        (
            "named-raw-destination",
            "invalid explicit type conversion",
            "b",
        ),
        ("forge", "invalid explicit type conversion", "0 as raw *u8"),
        (
            "asm-handle",
            "asm binding requires a single-word ABI value",
            "b",
        ),
        (
            "asm-handle-output",
            "asm binding requires a single-word ABI value",
            "b",
        ),
        (
            "runtime-length",
            "requires a compile-time value",
            "len(alloc(0))",
        ),
    ] {
        let prefix = format!("| BUF-01.{id} | `");
        let (body, _) = cases
            .lines()
            .find_map(|line| line.strip_prefix(&prefix)?.split_once("` | "))
            .unwrap();
        let declarations = if id == "named-raw-destination" {
            "type Addr raw *u8\n"
        } else {
            ""
        };
        let source = format!("package main\n{declarations}func main() {{ {body} }}\n");
        let error = compile(&source, None).expect_err(id);
        let body_start = source.find(body).unwrap();
        assert!(
            error.diagnostics().iter().any(|diagnostic| {
                let span = diagnostic.primary.span;
                diagnostic.message.contains(cause)
                    && span.start >= body_start
                    && span.end <= body_start + body.len()
                    && source.get(span.start..span.end) == Some(offending)
            }),
            "{id}: {error:?}"
        );
    }
}

#[test]
fn buffer_package_initializer_requires_a_constant_size() {
    let source = "package main\nvar Size:u32 = 1\nvar Bytes = [1]buffer{alloc(Size)}\nfunc main(){_ = Bytes}\n";
    let error = compile(source, None).unwrap_err();
    assert!(
        error
            .diagnostics()
            .iter()
            .any(|d| d.message.contains("constant")),
        "{error:?}"
    );
}
