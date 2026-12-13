//! 仕様由来の固定入力と期待。operator-contracts.mdの各caseに対応する。
use crate::{diagnostic::Severity, test_support::compile};
fn accept(id: &str, source: &str) {
    compile(source, None).unwrap_or_else(|e| panic!("{id}: {e}"));
}
fn reject(id: &str, source: &str, cause: &str) {
    reject_cause(id, source, cause, None);
}
fn reject_operand(id: &str, source: &str, expression: &str, operand: &str) {
    reject_cause(id, source, expression, Some(operand));
}
fn reject_cause(id: &str, source: &str, cause: &str, operand: Option<&str>) {
    crate::ond::parse_source_file(crate::source::FileId(0), source)
        .expect("operator case must parse");
    let error = match compile(source, None) {
        Err(error) => error,
        Ok(_) => panic!("{id}: expected semantic rejection, compilation succeeded"),
    };
    let start = source.find(cause).unwrap();
    let end = start + cause.len();
    assert!(
        error
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && !d.primary.span.is_synthetic()
                && d.primary.span.start < d.primary.span.end
                && d.primary.span.start >= start
                && d.primary.span.end <= end
                && operand.is_none_or(|operand| {
                    let at = start + cause.find(operand).unwrap();
                    d.primary.span.start < at + operand.len() && d.primary.span.end > at
                })),
        "{id}: {error}"
    );
}

#[test]
fn op_01_custom_before_inherited_builtin() {
    accept(
        "OP-01.custom-before-inherited-builtin",
        r###"package main
type Number i32
operator (self: Number) +(_: Number) -> bool { return true }
func observe() -> bool { return (1 as Number) + (2 as Number) }
func main() {_ = observe }
"###,
    );
}

#[test]
fn op_01_custom_result_context_reject() {
    reject(
        "OP-01.custom-result-context-reject",
        r###"package main
type Number i32
operator (self: Number) +(rhs: Number) -> bool { return true }
func observe() -> Number { return (1 as Number) + (2 as Number) }
func main() {}
"###,
        r###"(1 as Number) + (2 as Number)"###,
    );
}

#[test]
fn op_01_custom_one_result_declaration() {
    reject(
        "OP-01.custom-one-result-declaration",
        r###"package main
type Number i32
operator (self: Number) +(rhs: Number) {}
func main() {}
"###,
        r###"operator (self: Number) +(rhs: Number) {}"###,
    );
}

#[test]
fn op_01_literal_parameter() {
    accept(
        "OP-01.literal-parameter",
        r###"package main
type N i32
operator (self:N) +(_:u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+1}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_literal_parenthesized() {
    accept(
        "OP-01.literal-parenthesized",
        r###"package main
type N i32
operator (self:N) +(_:u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+(1)}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_literal_expression_context() {
    accept(
        "OP-01.literal-expression-context",
        r###"package main
type N i32
operator (self:N) +(_:u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+(1+2)}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_nil_parameter_context() {
    accept(
        "OP-01.nil-parameter-context",
        r###"package main
type N i32
operator (self:N) +(_:*u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+nil}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_literal_overflow() {
    reject_operand(
        "OP-01.literal-overflow",
        r###"package main
type N i32
operator (self:N) +(rhs:u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+256}
func main(){}
"###,
        r###"n+256"###,
        r###"256"###,
    );
}

#[test]
fn op_01_literal_negative() {
    reject_operand(
        "OP-01.literal-negative",
        r###"package main
type N i32
operator (self:N) +(rhs:u8)->bool{return true}
func observe()->bool{n:=2 as N;return n+(-1)}
func main(){}
"###,
        r###"n+(-1)"###,
        r###"(-1)"###,
    );
}

#[test]
fn op_01_literal_result_context() {
    reject(
        "OP-01.literal-result-context",
        r###"package main
type N i32
operator (self:N) +(rhs:u8)->bool{return true}
func observe()->N{n:=2 as N;return n+1}
func main(){}
"###,
        r###"n+1"###,
    );
}

#[test]
fn op_01_explicit_operand_builtin() {
    accept(
        "OP-01.explicit-operand-builtin",
        r###"package main
type N i32
operator (self:N) +(_:u8)->bool{return true}
func observe()->N{n:=2 as N;return n+(1 as N)}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_literal_kind_reject() {
    reject_operand(
        "OP-01.literal-kind-reject",
        r###"package main
type N i32
operator (self:N) +(rhs:bool)->bool{return true}
func observe()->bool{n:=2 as N;return n+1}
func main(){}
"###,
        r###"n+1"###,
        r###"1"###,
    );
}

#[test]
fn op_01_literal_kind_accept() {
    accept(
        "OP-01.literal-kind-accept",
        r###"package main
type N i32
operator (self:N) +(_:bool)->bool{return true}
func observe()->bool{n:=2 as N;return n+true}
func main(){_ = observe }
"###,
    );
}

#[test]
fn op_01_rhs_overloads() {
    let source = r#"package main
type N u32
type B u32
operator (self:N) +(_:u8)->N{return (10 as N)}
operator (self:*N) +(_:B)->N{return (20 as N)}
func observe()->(N,N,N){n:=2 as N;a:=n+(3 as u8);n+=(3 as B);return a,n,n+(1 as N)}
func main(){_=observe}
"#;
    let compilation = compile(source, None).unwrap_or_else(|e| panic!("OP-01.rhs-overloads: {e}"));
    assert_eq!(
        crate::memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10, 20, 21]
    );
}

#[test]
fn op_01_rhs_overload_literal_selection() {
    let template = r#"package main
type N u32
type B u32
type C struct{}
operator (self:N) +(_:u8)->N{return 10 as N}
operator (self:N) +(_:OTHER)->bool{return true}
func observe()->N{n:=2 as N;return n+(EXPR)}
func main(){_=observe}
"#;
    let source = template.replace("OTHER", "C").replace("EXPR", "1+2");
    let compilation =
        compile(&source, None).unwrap_or_else(|e| panic!("OP-01.rhs-overload-literal-kind: {e}"));
    assert_eq!(
        crate::memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10]
    );

    for (id, parameter, expression) in [
        ("OP-01.rhs-overload-literal-ambiguous", "B", "1+2"),
        ("OP-01.rhs-overload-range-ambiguous", "B", "256"),
    ] {
        let source = template
            .replace("OTHER", parameter)
            .replace("EXPR", expression);
        let cause = format!("n+({expression})");
        reject_operand(id, &source, &cause, expression);
        let error = compile(&source, None).unwrap_err();
        assert!(
            error.to_string().contains("ambiguous binary operator"),
            "{id}: {error}"
        );
    }
}
