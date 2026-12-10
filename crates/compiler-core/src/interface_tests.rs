use crate::test_support::compile;

#[test]
fn interface_composition_accepts_exact_signature_unions_and_recursive_signatures() {
    for source in [
        "type A interface { Clone() -> B }; type B interface { A }",
        "type A interface { B }; type B interface { Clone() -> A }",
        "type A interface { Run(u32) -> u32 }; type B interface { A; Run(value:u32) -> u32 }",
    ] {
        let source = format!("package main\n{source}\nfunc main() {{}}\n");
        compile(&source, None).unwrap_or_else(|error| panic!("{source}\n{error}"));
    }
}

#[test]
fn composition_rejects_invalid_declarations() {
    for (declaration, expected) in [
        (
            "type A interface {}",
            "interface requires at least one method",
        ),
        (
            "type A interface { _() }",
            "blank identifier cannot name a method",
        ),
        (
            "type A interface { B }; type B interface { A }",
            "direct recursive type",
        ),
        (
            "type A interface { Get() -> u32 }; type B interface { A; Get() -> i32 }",
            "conflicting interface method",
        ),
        (
            "type A interface { u32 }",
            "embedded interface member requires a named interface type",
        ),
        (
            "type A interface { Get() }; type B struct { A }",
            "embedded field requires a named struct value type",
        ),
        (
            "type A u32; type B struct { A }",
            "embedded field requires a named struct value type",
        ),
        (
            "type A struct {}; type B struct { *A }",
            "expected identifier",
        ),
        (
            "type A struct {}; type B struct { A; A: A }",
            "duplicate struct field",
        ),
        ("func interface() {}", "expected identifier"),
    ] {
        let source = format!("package main\n{declaration}\nfunc main() {{}}\n");
        let error = compile(&source, None).expect_err(declaration);
        assert!(error.to_string().contains(expected), "{source}\n{error}");
    }
}

#[test]
fn composition_checks_method_sets_conversion_direction_and_embedded_identity() {
    let declarations = r#"
type Inner struct { value:u32 }
func (inner:*Inner) Set() { inner.value = 42 }
type Outer struct { Inner }
type Plain struct { Inner:Inner }
type Settable interface { Set() }
type Bigger interface { Settable; Reset() }
"#;
    for (body, expected) in [
        (
            "var value:Outer; _ = value as Settable",
            "interface conversion requires method",
        ),
        (
            "var value:Outer; var set:Settable = &value",
            "type mismatch",
        ),
        (
            "var value:Settable; _ = value as Bigger",
            "static method subset",
        ),
        (
            "var value:Settable; _ = value == value",
            "only be compared to nil",
        ),
        (
            "var value:Outer; _ = value as Plain",
            "invalid explicit type conversion",
        ),
        ("var value:Outer; var inner:Inner = value", "type mismatch"),
    ] {
        let source = format!("package main\n{declarations}\nfunc main() {{ {body} }}\n");
        let error = compile(&source, None).expect_err(body);
        assert!(error.to_string().contains(expected), "{source}\n{error}");
    }
    let source = format!(
        "package main\n{declarations}\nfunc main() {{ var value:Outer; value.Set(); _ = (&value) as Settable; }}\n"
    );
    compile(&source, None).unwrap();
}

#[test]
fn composition_reports_diamond_ambiguity_and_explicit_paths_work() {
    let declarations = r#"
type Leaf struct { Value:u32 }
func (leaf:Leaf) Get() -> u32 { return leaf.Value }
type Left struct { Leaf }
type Right struct { Leaf }
type Both struct { Left; Right }
type Reader interface { Get() -> u32 }
"#;
    for body in ["_ = value.Value", "_ = value.Get()", "_ = value as Reader"] {
        let source =
            format!("package main\n{declarations}\nfunc main() {{ var value:Both; {body} }}\n");
        let error = compile(&source, None).expect_err(body);
        assert!(
            error.to_string().contains("ambiguous promoted"),
            "{source}\n{error}"
        );
    }
    let source = format!(
        "package main\n{declarations}\nfunc main() {{ var value:Both; value.Left.Value = 42; _ = value.Left.Leaf.Get(); }}\n"
    );
    compile(&source, None).unwrap();
}
