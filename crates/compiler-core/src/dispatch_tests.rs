use crate::test_support::compile;

#[test]
fn variadic_rejects_invalid_calls_and_incompatible_signatures() {
    for (source, diagnostic) in [
        (
            "func F(xs: ...u32, n:u32) {}",
            "variadic parameter must be last",
        ),
        (
            "type S u32\noperator (s:S) + (xs:...u32) -> S { return s }",
            "operator signatures require fixed parameters",
        ),
        ("func main() { F() }", "expects at least 1 arguments"),
        (
            "func main() { var s:[]u32; F(s..., 0) }",
            "spread requires a variadic argument",
        ),
        (
            "func main() { var s:[]u32; F(0, 1, s...) }",
            "one final spread",
        ),
        (
            "func main() { var s:[]u32; F(0, s..., s...) }",
            "one final spread",
        ),
        (
            "type Index u32\nfunc main() { var s:[]Index; F(0, s...) }",
            "identical slice element types",
        ),
        ("func main() { var s:[]u32; F(0, s) }", "type mismatch"),
        (
            "func main() { var f:func(u32, []u32) = F }",
            "type mismatch",
        ),
        (
            "func main() { var f:func(u32, ...u32); var g:func(u32, []u32); f = g }",
            "type mismatch",
        ),
        (
            "type S struct {}\nfunc (s:S) Read(xs:[]u32) {}\ntype I interface { Read(...u32) }\nfunc main() { var s:S; _ = s as I }",
            "signature",
        ),
    ] {
        let mut text = String::from("package main\n");
        if !source.starts_with("func F(") {
            text.push_str("func F(n:u32, xs:...u32) {}\n");
        }
        text.push_str(source);
        if !source.contains("func main(") {
            text.push_str("\nfunc main() {}\n");
        }
        assert_rejected(&text, diagnostic);
    }
}

#[test]
fn switch_rejects_invalid_labels_and_flow() {
    for (statement, diagnostic) in [
        ("switch x { case 1 + 1, 2: }", "duplicate switch case value"),
        (
            "switch x { case 1:; default:; case 2 - 1: }",
            "duplicate switch case value",
        ),
        ("switch x { default:; default: }", "duplicate default"),
        ("switch x { case y: }", "compile-time value"),
        ("switch x { case true: }", "bool type"),
        (
            "switch 0.0 { case -0.0, 0.0: }",
            "duplicate switch case value",
        ),
        ("switch []u32{} { default: }", "builtin equality"),
        ("switch x { case 1: break }", "enclosing loop"),
        ("switch x { case 1: continue }", "enclosing loop"),
        ("switch x { case 1: fallthrough }", "final switch clause"),
        (
            "switch x { case 1: fallthrough; x = 2; default: }",
            "final statement",
        ),
        (
            "switch x { case 1: if true { fallthrough }; default: }",
            "final statement",
        ),
        (
            "switch x { case 1: z := 2; case 2: _ = z }",
            "unknown identifier",
        ),
        ("switch { default: }", "expected expression"),
        ("switch x; y { case 1: }", "expected `{`"),
        ("fallthrough", "final statement"),
    ] {
        assert_rejected(
            &format!("package main\nfunc main() {{ var x,y:u32; {statement} }}\n"),
            diagnostic,
        );
    }
}

fn assert_rejected(source: &str, diagnostic: &str) {
    let errors = compile(source, None).unwrap_err();
    assert!(
        errors
            .diagnostics()
            .iter()
            .any(|error| error.message.contains(diagnostic)),
        "{source}\nexpected {diagnostic:?}, found {errors:?}"
    );
}
