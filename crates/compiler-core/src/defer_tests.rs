use crate::test_support::{compile, reject};

#[test]
fn named_results_require_their_own_binding_and_share_the_function_scope() {
    for (declarations, expected) in [
        ("func result() -> n: u32 { return n }", "expected"),
        (
            "func result() -> (_: u32) { return 0 }",
            "non-blank identifier",
        ),
        ("func result() -> (n: u32) {}", "missing return"),
        (
            "func result() -> (n: u32) { return }",
            "return value count mismatch",
        ),
        (
            "func result() -> (n: u32) { return 1 }",
            "must directly name result `n`",
        ),
        (
            "func result() -> (n: u32) { return n+1 }",
            "must directly name result `n`",
        ),
        (
            "func result() -> (n: u32) { return u32(n) }",
            "must directly name result `n`",
        ),
        (
            "func result() -> (a: u32, b: u32) { return b,a }",
            "must directly name result `a`",
        ),
        (
            "func result() -> (a: u32, bool) { return result() }",
            "return value count mismatch",
        ),
        (
            "func result(n:u32) -> (n: u32) { return n }",
            "duplicate local declaration `n`",
        ),
        (
            "func result() -> (n: u32, n: u32) { return n,n }",
            "duplicate local declaration `n`",
        ),
        (
            "func result() -> (n: u32) { { var n:u32; _=n }; return n }",
            "duplicate local declaration `n`",
        ),
        (
            "func result() -> (n: u32) { { const n=1; _=n }; return n }",
            "duplicate local declaration `n`",
        ),
        (
            "func result() -> (n: u32) { { n:=1; _=n }; return n }",
            "duplicate local declaration `n`",
        ),
        (
            "func result() -> (n: u32) { defer func(){ n=2 }(); return n }",
            "captures are read-only",
        ),
    ] {
        let source = format!("package main\n{declarations}\nfunc main() {{}}\n");
        let error = compile(&source, None).unwrap_err().to_string();
        assert!(error.contains(expected), "{source}\n{error}");
    }
    compile(
        "package main\nfunc single()->(n:u32){return (n)}\nfunc stop()->(n:u32){_= &n; trap \"stop\"}\nfunc main(){var callback:func()->(doc:u32)=single; _=callback(); _=stop}\n",
        None,
    )
    .unwrap();
}

#[test]
fn defer_requires_a_call() {
    reject(
        "package main\nfunc main() { defer 1 }\n",
        None,
        "defer requires a function or method call",
        "1",
    );
    compile(
        "package main\nfunc main() { for n:=0; n<1; n+=1 { defer func() { return }() } }\n",
        None,
    )
    .unwrap();
}

#[test]
fn lambda_capture_bindings_are_read_only_and_unsafe_is_lexical() {
    for (body, expected) in [
        ("var x=1; _=func(){ x=2 }", "captures are read-only"),
        (
            "var x=1; _=func(){ _ = &x }",
            "address-of requires an addressable expression",
        ),
        (
            "unsafe { _=func(){ _ = 0 as raw *u32 } }",
            "operation requires an `unsafe` block",
        ),
        (
            "var f=func(){}; _=(f==f)",
            "function values can only be compared to nil",
        ),
        ("_=func()->u32 {}", "missing return in lambda"),
        (
            "unsafe { var f=func(){}; asm(r1<-f) {} }",
            "asm binding requires a single-word ABI value",
        ),
    ] {
        let source = format!("package main\nfunc main(){{{body}}}\n");
        let error = compile(&source, None).unwrap_err().to_string();
        assert!(error.contains(expected), "{source}\n{error}");
    }
    compile(
        "package main\nfunc main(){ var x=1; var p=&x; var f=func(x:i32){ x+=1; *p=x; unsafe { _ = 0 as raw *u32 } }; f(2) }\n",
        None,
    ).unwrap();
}
