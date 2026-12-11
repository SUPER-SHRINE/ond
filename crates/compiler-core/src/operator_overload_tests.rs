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
fn compound_index_assignment_freezes_getter_and_setter_receivers() {
    let compilation = test_support::compile(
        r#"package main
type Buffer struct { values: [1]u32 }
operator (self: *Buffer) [](index: u32) -> u32 { return self.values[index] }
operator (self: *Buffer) []=(index: u32, value: u32) { self.values[index] = value }
func redirect(pointer: **Buffer, target: *Buffer) -> u32 {
    *pointer = target
    return 1
}
func observe() -> (u32, u32) {
    a := Buffer{values: [1]u32{4}}
    b := Buffer{values: [1]u32{20}}
    pointer := &a
    (&pointer)[0] += redirect(&pointer, &b)
    return a.values[0], b.values[0]
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index assignment should compile");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [5, 20]
    );
}

#[test]
fn compound_index_assignment_resolves_getter_before_index() {
    let compilation = test_support::compile(
        r#"package main
type Buffer struct { values: [1]u32 }
operator (self: *Buffer) [](index: u32) -> u32 { return self.values[index] }
operator (self: *Buffer) []=(index: u32, value: u32) { self.values[index] = value }
func redirect(pointer: **Buffer, target: *Buffer) -> u32 {
    *pointer = target
    return 0
}
func observe() -> (u32, u32) {
    a := Buffer{values: [1]u32{4}}
    b := Buffer{values: [1]u32{20}}
    pointer := &a
    (&pointer)[redirect(&pointer, &b)] += 1
    return a.values[0], b.values[0]
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index assignment should compile");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [5, 20]
    );
}

#[test]
fn compound_index_assignment_dereferences_binary_receiver_before_rhs() {
    let compilation = test_support::compile(
        r#"package main
type N struct { value: u32 }
type Buffer struct { values: [1]N }
var result: N
operator (self: *Buffer) [](index: u32) -> *N { return &self.values[index] }
operator (self: *Buffer) []=(index: u32, value: *N) { self.values[index] = *value }
operator (self: N) + (other: u32) -> *N {
    result.value = self.value + other
    return &result
}
func change(value: *N) -> u32 { value.value = 9; return 2 }
func observe() -> u32 {
    buffer := Buffer{values: [1]N{N{value: 1}}}
    buffer[0] += change(&buffer.values[0])
    return buffer.values[0].value
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index assignment should compile");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [3]
    );
}

#[test]
fn unary_binary_and_len_operators_execute() {
    test_support::compile(
        r#"package main

type Number struct { value: i32 }

operator (lhs: Number) + (rhs: Number) -> Number {
    return Number{value: lhs.value + rhs.value}
}

operator (value: Number) - () -> Number {
    return Number{value: 0 - value.value}
}

operator (value: Number) len() -> u32 {
    return value.value as u32
}

func observe() -> (i32, u32) {
    value := -Number{value: 3} + Number{value: 8}
    return value.value, len(value)
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("operators should compile");
}

#[test]
fn index_getter_and_setter_execute() {
    let compilation = test_support::compile(
        r#"package main

type Buffer struct {
    values: [2]u32
}

operator (buffer: *Buffer) [](index: u32) -> *u32 {
    return &buffer.values[index]
}

operator (buffer: *Buffer) []=(index: u32, value: u32) {
    buffer.values[index] = value
}

func observe() -> u32 {
    buffer := Buffer{values: [2]u32{4, 9}}
    buffer[1] = 12
    return *buffer[1]
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("index operators should compile");

    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [12]
    );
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
fn compound_index_assignment_evaluates_index_once() {
    let compilation = test_support::compile(
        r#"package main

type Buffer struct { values: [1]u32 }

operator (buffer: *Buffer) [](index: u32) -> u32 {
    return buffer.values[index]
}

operator (buffer: *Buffer) []=(index: u32, value: u32) {
    buffer.values[index] = value
}

func next(calls: *u32) -> u32 {
    *calls += 1
    return 0
}

func observe() -> (u32, u32) {
    buffer := Buffer{values: [1]u32{4}}
    var calls: u32 = 0
    (&buffer)[next(&calls)] += 3
    return buffer.values[0], calls
}

func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index assignment should compile");

    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [7, 1]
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
fn pointer_operators_are_found_through_a_bridge_import() {
    let compilation = test_support::compile_files(&[
        (
            "main.ond",
            r#"package main
import facade "test/bridge"

func observe() -> u32 {
    values := facade.Make()
    return *(&values)[0]
}

func main() {_ = observe }
"#,
        ),
        (
            "bridge/bridge.ond",
            r#"package bridge
import ownerpkg "test/owner"

func Make() -> ownerpkg.Values {
    return ownerpkg.Values{Data: [1]u32{37}}
}
"#,
        ),
        (
            "owner/owner.ond",
            r#"package owner

type Values struct { Data: [1]u32 }

operator (values: *Values) [](index: u32) -> *u32 {
    return &values.Data[index]
}
"#,
        ),
    ])
    .expect("pointer operators should be found in the receiver owner package");

    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [37]
    );
}

#[test]
fn imported_struct_operators_are_discovered_from_the_owner_package() {
    test_support::compile(
        r#"package main
import "test/shared"

type Pair struct { Values: [1]u32 }
func (pair: *Pair) Get(index: u32) -> u32 { return pair.Values[index] }

func main() {
    pair := Pair{Values: [1]u32{7}}
    var values = shared.List{Values:pair.Values}
    _ = values[0]
}
"#,
        Some(
            r#"package shared

type List struct { Values: [1]u32 }
func (values: List) Get(index: u32) -> u32 { return values.Values[index] }

operator (values: List) [](index: u32) -> u32 {
    return values.Get(index)
}
"#,
        ),
    )
    .expect("an imported struct operator should be available by operand type");
}

#[test]
fn struct_operators_are_found_through_a_bridge_import() {
    test_support::compile_files(&[
        (
            "main.ond",
            r#"package main
import facade "test/bridge"

func main() {
    values := facade.Make()
    _ = values[0]
}
"#,
        ),
        (
            "bridge/bridge.ond",
            r#"package bridge
import ownerpkg "test/owner"

type Pair struct { Values: [1]u32 }
var pair = Pair{Values: [1]u32{37}}
func (pair: *Pair) Get(index: u32) -> u32 { return pair.Values[index] }

func Make() -> ownerpkg.List {
    return ownerpkg.List{Values:pair.Values}
}
"#,
        ),
        (
            "owner/owner.ond",
            r#"package owner

type List struct { Values: [1]u32 }
func (values: List) Get(index: u32) -> u32 { return values.Values[index] }

operator (values: List) [](index: u32) -> u32 {
    return values.Get(index)
}
"#,
        ),
    ])
    .expect("struct operators should be found in the receiver owner package");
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
fn compound_index_assignment_reuses_the_base_with_resolved_receivers() {
    let compilation = test_support::compile(
        r#"package main
type Buffer struct { values: [1]u32 }
operator (self: *Buffer) [](index: u32) -> u32 { return self.values[index] }
operator (self: *Buffer) []=(index: u32, value: u32) { self.values[index] = value }
func observe() -> u32 {
    buffer := Buffer{values: [1]u32{4}}
    buffer[0] += 1
    return buffer.values[0]
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index assignment should auto-address getter and setter self");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [5]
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
fn compound_index_assignment_evaluates_converted_base_once() {
    let compilation = test_support::compile(
        r#"package main
type Buffer struct { values: [1]u32 }
operator (self: *Buffer) [](index: u32) -> u32 { return self.values[index] }
operator (self: *Buffer) []=(index: u32, value: u32) { self.values[index] = value }
func next(buffer: *Buffer, calls: *u32) -> *Buffer {
    *calls += 1
    return buffer
}
func observe() -> (u32, u32) {
    buffer := Buffer{values: [1]u32{4}}
    var calls: u32 = 0
    (*next(&buffer, &calls))[0] += 1
    return buffer.values[0], calls
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("converted base should be evaluated once");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [5, 1]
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
fn compound_index_assignment_passes_dereferenced_receivers() {
    let compilation = test_support::compile(
        r#"package main
type Buffer struct { values: [1]u32 }
operator (self: *Buffer) [](index: u32) -> u32 { return self.values[index] }
operator (self: *Buffer) []=(index: u32, value: u32) { self.values[index] = value }
func observe() -> u32 {
    buffer := Buffer{values: [1]u32{4}}
    pointer := &buffer
    (&pointer)[0] += 1
    return buffer.values[0]
}
func main() {_ = observe }
"#,
        None,
    )
    .expect("compound index getter and setter should auto-dereference self");
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [5]
    );
}
