use crate::{
    Severity,
    conformance::{Case, Expected, ExpectedDiagnostic, Layer, Location, Message, SourceFile, run},
    test_support::compile,
};

#[test]
fn slice_bound_syntax_matches_slice_01() {
    for (id, expression, phase) in [
        ("SLICE-01.missing-lower-bound", "s[:1]", Layer::Parse),
        ("SLICE-01.missing-upper-bound", "s[0:]", Layer::Parse),
        ("SLICE-01.missing-both-bounds", "s[:]", Layer::Parse),
        ("SLICE-01.explicit-bounds", "s[0:len(s)]", Layer::Core),
    ] {
        let source = format!(
            "package main\nfunc main() {{\n    var s = []u32{{1}}\n    _ = {expression}\n}}\n"
        );
        let missing_bound = [ExpectedDiagnostic {
            severity: Severity::Error,
            message: Message::Contains("expected expression"),
            location: Location::WithinSource {
                file: "main.ond",
                text: expression,
                occurrence: 0,
            },
        }];
        run(&Case {
            id,
            specs: &["SLICE-01"],
            layer: phase,
            manifest: true,
            files: &[SourceFile {
                path: "main.ond",
                text: &source,
            }],
            expected: if phase == Layer::Parse {
                Expected::Reject(&missing_bound)
            } else {
                Expected::Accept(&[])
            },
        })
        .unwrap_or_else(|error| panic!("{error}"));
    }
}

#[test]
fn slice_syntax_and_type_boundaries_reject_invalid_operands() {
    for (statement, expected) in [
        ("var x: []u32 = nil", "nil requires"),
        ("_ = s == nil", "nil requires"),
        ("_ = s == s", "invalid binary operand"),
        ("_ = [1]u32{1}[0:1]", "slice type required"),
        ("_ = p[0]", "indexing requires"),
        ("var i:i32; _ = s[i]", "expected `u32`"),
        ("var i:i32; _ = s[i:1]", "expected `u32`"),
        ("var i:i32; _ = make([]u32, i)", "expected `u32`"),
        ("_ = make([1]u32, 1)", "slice type required"),
        ("_ = append(s, 3, s...)", "one spread argument"),
        (
            "_ = append(s, []i32{3}...)",
            "identical slice element types",
        ),
        ("_ = []u32{0:1}", "positional elements"),
        (
            "f(s...)",
            "spread requires a variadic argument or append(slice, other...)",
        ),
    ] {
        let source = format!(
            "package main\nfunc f(s:[]u32){{}}\nfunc main(){{var s:[]u32; var p: *[]u32; {statement}}}"
        );
        let error = compile(&source, None).unwrap_err().to_string();
        assert!(error.contains(expected), "{statement}: {error}");
    }
}

#[test]
fn slice_known_bounds_and_allocation_overflow_are_rejected() {
    for (expression, expected) in [
        ("[]u32{1}[1]", "constant index out of bounds"),
        ("make([]u32, 3)[0:4]", "constant slice range out of bounds"),
        ("s[1:0]", "constant slice range out of bounds"),
        ("make([]u32, 3, 2)", "slice length exceeds capacity"),
        (
            "make([]u64, 0, 536870912)",
            "slice allocation size overflow",
        ),
        (
            "append(make([]Empty, 4294967295), Empty{})",
            "slice capacity overflow",
        ),
    ] {
        let source = format!(
            "package main\ntype Empty struct {{}}\nfunc main(){{var s: []u32; _ = {expression}}}"
        );
        let error = compile(&source, None).unwrap_err().to_string();
        assert!(error.contains(expected), "{expression}: {error}");
    }
}

#[test]
fn empty_is_the_only_slice_literal_for_constant_initializers() {
    compile(
        "package main\nconst Empty=[]u32{}\nvar Global=Empty\nfunc main(){}",
        None,
    )
    .expect("empty slice is a constant");
    for value in [
        "[]u32{1}",
        "make([]u32, 0)",
        "append([]u32{}, 1)",
        "len([]u32{})",
        "cap([]u32{})",
    ] {
        let source = format!("package main\nconst Value={value}\nfunc main(){{}}");
        let error = compile(&source, None).unwrap_err().to_string();
        assert!(error.contains("compile-time value"), "{value}: {error}");
    }
}
