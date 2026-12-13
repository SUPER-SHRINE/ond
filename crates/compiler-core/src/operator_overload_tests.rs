use crate::{memory_test_vm, test_support};

#[test]
fn builtin_compound_index_captures_a_pointer_call_once() {
    let compilation = test_support::compile("package main\nvar A:[1]u32\nvar Trace:u32\nfunc base()->*[1]u32{Trace=Trace*10+1;return &A}\nfunc index()->u32{Trace=Trace*10+2;return 0}\nfunc rhs()->u32{Trace=Trace*10+3;return 3}\nfunc observe()->(u32,u32){A[0]=7;Trace=0;base()[index()]+=rhs();return A[0],Trace}\nfunc main(){_ = observe }\n", None).unwrap();
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10, 123]
    );
}

#[test]
fn builtin_compound_index_freezes_the_pointer_before_index_effects() {
    let compilation = test_support::compile("package main\nvar A:[1]u32\nvar B:[1]u32\nvar P:*[1]u32\nfunc index()->u32{P=&B;return 0}\nfunc observe()->(u32,u32){A[0]=7;B[0]=20;P=&A;P[index()]+=3;return A[0],B[0]}\nfunc main(){_ = observe }\n", None).unwrap();
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10, 20]
    );
}

#[test]
fn compound_assignment_dereferences_receiver_before_rhs() {
    let compilation = test_support::compile(
        r#"package main
type N struct { value: u32 }
var result: N
operator (self: N) + (other: u32) -> *N {
    result.value = self.value + other
    return &result
}
func change(value: *N) -> u32 { value.value = 9; return 2 }
func observe() -> u32 {
    value := N{value: 1}
    pointer := &value
    pointer += change(&value)
    return pointer.value
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound assignment should compile");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [3]
    );
}

#[test]
fn unary_and_binary_operators_execute() {
    test_support::compile(
        r#"package main

type Number struct { value: i32 }

operator (lhs: Number) + (rhs: Number) -> Number {
    return Number{value: lhs.value + rhs.value}
}

operator (value: Number) - () -> Number {
    return Number{value: 0 - value.value}
}

func observe() -> i32 {
    value := -Number{value: 3} + Number{value: 8}
    return value.value
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("operators should compile");
}

#[test]
fn operator_is_contextual_and_can_name_a_field() {
    test_support::compile(
        r#"package main

type Value struct { operator: u32 }

func main() {
    value := Value{operator: 1}
    operator := value.operator
    _ = operator
}
"#,
        None,
    )
    .expect("operator should remain usable as an identifier outside declarations");
}

#[test]
fn compound_assignment_uses_binary_operator() {
    let compilation = test_support::compile(
        r#"package main

type Number struct { value: u32 }

operator (lhs: Number) + (rhs: u32) -> Number {
    return Number{value: lhs.value + rhs}
}

func observe() -> u32 {
    value := Number{value: 4}
    value += 7
    return value.value
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("compound assignment should use the matching binary operator");

    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [11]
    );
}

#[test]
fn constant_length_array_declarations_allow_identifier_lengths() {
    let compilation = test_support::compile(
        r#"package main

const N = 1
type Buffer [N]u32

func observe() -> u32 {
    value := Buffer{23}
    return value[0]
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("a declared constant in brackets should remain an array length");

    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [23]
    );
}

#[test]
fn an_identifier_index_can_still_produce_a_callable_value() {
    test_support::compile(
        r#"package main

func answer() -> u32 { return 42 }

func observe() -> u32 {
    callbacks := [1]func() -> u32{answer}
    var index: u32 = 0
    return callbacks[index]()
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("an indexed function value should be callable");
}

#[test]
fn pointer_and_value_operator_receivers_are_duplicates() {
    let error = test_support::compile(
        r#"package main
type Number struct { value: u32 }
operator (self: Number) + (other: Number) -> Number { return self }
operator (self: *Number) + (other: Number) -> Number { return other }
func main() {}
"#,
        None,
    )
    .expect_err("pointer and value receivers share an operator slot");
    assert!(error.diagnostics().iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("duplicate operator declaration")
    }));
}

#[test]
fn unary_and_binary_forms_share_a_receiver_without_conflicting() {
    test_support::compile(
        r#"package main
type Number struct { value: u32 }
operator (self: Number) + () -> Number { return self }
operator (self: Number) + (_: Number) -> Number { return self }
func main() { value := Number{value: 1}; _ = +value; _ = value + value }
"#,
        None,
    )
    .expect("arity distinguishes unary and binary operator forms");
}

#[test]
fn operator_self_uses_one_implicit_address_or_dereference() {
    let compilation = test_support::compile(
        r#"package main
type Number struct { value: u32 }
operator (self: *Number) + (other: u32) -> u32 { return self.value + other }
operator (self: Number) * (other: u32) -> u32 { return self.value + other }
func observe() -> (u32, u32) {
    value := Number{value: 7}
    return value + 3, (&value) * 2
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("operator self should auto-address and auto-dereference");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10, 9]
    );
}

#[test]
fn operator_auto_address_requires_addressable_self() {
    let error = test_support::compile(
        r#"package main
type Number struct { value: u32 }
operator (self: *Number) + (other: u32) -> u32 { return self.value + other }
func create() -> Number { return Number{value: 7} }
func main() { _ = create() + 3 }
"#,
        None,
    )
    .expect_err("temporary receiver cannot be auto-addressed");
    assert!(
        error
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message.contains("operand")),
        "{:?}",
        error.diagnostics()
    );
}

#[test]
fn other_operator_operands_are_exact() {
    let error = test_support::compile(
        r#"package main
type Number struct { value: u32 }
operator (self: Number) + (other: Number) -> Number { return self }
func main() {
    left := Number{value: 1}
    right := Number{value: 2}
    _ = left + &right
}
"#,
        None,
    )
    .expect_err("other operands cannot be auto-dereferenced");
    assert!(
        error
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message.contains("assignment type mismatch")),
        "{:?}",
        error.diagnostics()
    );
}

#[test]
fn compound_assignment_passes_the_resolved_pointer_receiver() {
    let compilation = test_support::compile(
        r#"package main
type N struct { value: u32 }
operator (self: *N) + (other: u32) -> N {
    return N{value: self.value + other}
}
func observe() -> u32 {
    value := N{value: 1}
    value += 2
    return value.value
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound assignment should preserve auto-addressed self");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [3]
    );
}

#[test]
fn double_pointer_operand_finds_pointer_receiver_in_one_step() {
    let compilation = test_support::compile(
        r#"package main
type N struct { value: u32 }
operator (self: *N) + (other: u32) -> u32 { return self.value + other }
func observe() -> u32 {
    value := N{value: 1}
    pointer := &value
    return (&pointer) + 2
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("**N should discover *N operator receiver");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [3]
    );
}

#[test]
fn operator_receiver_conversion_stops_after_one_dereference() {
    let error = test_support::compile(
        r#"package main
type N struct { value: u32 }
operator (self: *N) + (other: u32) -> u32 { return self.value + other }
func main() {
    value := N{value: 1}
    pointer := &value
    double := &pointer
    var two: u32 = 2
    _ = (&double) + two
}
"#,
        None,
    )
    .expect_err("***N cannot reach *N in one step");
    assert!(
        error
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message.contains("operand"))
    );
}

#[test]
fn compound_assignment_passes_the_resolved_value_receiver() {
    test_support::compile(
        r#"package main
type N struct { value: u32 }
operator (self: N) + (other: u32) -> *N {
    result := &N{}
    result.value = self.value + other
    return result
}
func main() {
    value := N{value: 1}
    pointer := &value
    pointer += 2
}
"#,
        None,
    )
    .expect("compound assignment should auto-dereference self in MIR");
}

#[test]
fn index_and_len_operator_declarations_are_rejected() {
    for (operator, signature, cause) in [
        ("[]", "(i: u32) -> u32", "["),
        ("[]=", "(i: u32, v: u32)", "["),
        ("len", "() -> u32", "len"),
    ] {
        let declaration =
            format!("operator (receiver: Buffer) {operator}{signature} {{ trap \"unused\" }}");
        let source = format!("package main\ntype Buffer [1]u32\n{declaration}\nfunc main() {{}}\n");
        test_support::reject(&source, None, "expected overloadable operator", cause);
    }
}

#[test]
fn result_context_alone_cannot_introduce_an_operator_receiver() {
    let compilation = test_support::compile(
        r#"package main
type N u32
operator (self:N) +(_:N)->N{return 99 as N}
func builtin()->N{return 1+2}
func custom(n:N)->N{return 1+n}
func observe()->(N,N){return builtin(),custom(2 as N)}
func main(){_=observe}
"#,
        None,
    )
    .unwrap();
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [3, 99]
    );
}

#[test]
fn nil_selects_a_pointer_overload_with_a_slice_overload_present() {
    let compilation = test_support::compile(
        r#"package main
type N struct{}
operator (self:N) +(_:*u8)->u32{return 10}
operator (self:N) +(_:[]u8)->u32{return 20}
func observe()->u32{return N{}+nil}
func main(){_=observe}
"#,
        None,
    )
    .unwrap();
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [10]
    );
}

#[test]
fn right_operand_context_in_compound_and_update_statements_can_be_ambiguous() {
    for statement in ["n += (1+2)", "n++"] {
        let source = format!(
            r#"package main
type N u32
type B u32
operator (self:N) +(_:u32)->N{{return 10 as N}}
operator (self:*N) +(_:B)->bool{{return true}}
func main(){{n:=2 as N;{statement}}}
"#
        );
        let error = test_support::compile(&source, None).unwrap_err();
        assert!(
            error.to_string().contains("ambiguous binary operator"),
            "{error}"
        );
    }
}

#[test]
fn compound_overload_result_type_is_checked_after_exact_rhs_selection() {
    test_support::reject(
        r#"package main
type N u32
type B u32
operator (self:N) +(_:N)->N{return 10 as N}
operator (self:N) +(_:B)->bool{return true}
func main(){n:=2 as N;b:=1 as B;n+=b}
"#,
        None,
        "type mismatch",
        "n+=b",
    );
}
