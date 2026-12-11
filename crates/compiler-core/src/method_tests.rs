use crate::{
    ir::hir,
    memory_test_vm,
    test_support::{compile, reject},
};

#[test]
fn value_and_pointer_methods_lower_to_direct_calls_with_exact_receivers() {
    let compilation = compile(
        "package main\n\
         type Counter struct { value: i32; }\n\
         func (counter: Counter) Value() -> i32 { return counter.value; }\n\
         func (counter: *Counter) Add(amount: i32) { counter.value += amount; }\n\
         func main() { var counter: Counter; counter.Value(); (&counter).Add(2); }\n",
        None,
    )
    .unwrap();
    let functions = compilation
        .hir
        .packages
        .iter()
        .flat_map(|package| &package.items)
        .filter_map(|item| match item {
            hir::Item::Func(function) => Some(function),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(functions.iter().any(|function| {
        function
            .canonical_name
            .contains("\u{1f}method.Counter.Value")
    }));
    assert!(
        functions
            .iter()
            .any(|function| { function.canonical_name.contains("\u{1f}method.Counter.Add") })
    );
}

#[test]
fn method_calls_implicitly_address_or_dereference_one_receiver_level() {
    let compilation = compile(
        "package main\n\
         type S struct { value: i32; }\n\
         func (s: *S) Set(value: i32) { s.value = value; }\n\
         func (s: S) Get() -> i32 { return s.value; }\n\
         type P *S\n\
         func (s: S) Which() -> i32 { return 1; }\n\
         func (p: P) Which() -> i32 { return 2; }\n\
         func (s: S) PreferAddress() -> i32 { return 1; }\n\
         func (p: *P) PreferAddress() -> i32 { return 2; }\n\
         func observe() -> i32 { var s = S { value: 1 }; s.Set(41); var p = &s; return p.Get() + 1; }\n\
         func exact() -> i32 { var s = S{}; var p = (&s) as P; return p.Which(); }\n\
         func implicitPriority() -> i32 { var p: P; return p.PreferAddress(); }\n\
         func main() { _ = observe; _ = exact; _ = implicitPriority }\n",
        None,
    )
    .unwrap();
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.observe", &[]).unwrap(),
        [42]
    );
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.exact", &[]).unwrap(),
        [2]
    );
    assert_eq!(
        memory_test_vm::execute(&compilation.mir, "main.implicitPriority", &[]).unwrap(),
        [2]
    );

    compile(
        "package main\ntype S struct {}\ntype P *S\nfunc (p: *P) Run() {}\nfunc main() { var p: P; p.Run(); }\n",
        None,
    )
    .unwrap();

    reject(
        "package main\ntype S struct {}\nfunc (s: *S) Run() {}\nfunc create() -> S { return S{}; }\nfunc main() { create().Run(); }\n",
        None,
        "unknown struct field `Run`",
        "create().Run",
    );
}

#[test]
fn methods_reject_duplicate_receiver_names_and_field_conflicts() {
    reject(
        "package main\ntype S struct {}\nfunc (s: S) Run() {}\nfunc (s: *S) Run() {}\nfunc main() {}\n",
        None,
        "duplicate method `S.Run`",
        "Run",
    );
    reject(
        "package main\ntype S struct { Run: i32; }\nfunc (s: *S) Run() {}\nfunc main() {}\n",
        None,
        "conflicts with a field",
        "Run",
    );
}

#[test]
fn methods_on_named_scalars_coexist_with_functions_but_are_not_values() {
    compile(
        "package main\ntype Count i32\nfunc (value: Count) Next() -> Count { return value + 1; }\nfunc Next(value: Count) -> Count { return value + 2; }\nfunc main() { var value: Count = 1 as Count; _ = value.Next(); _ = Next(value); }\n",
        None,
    )
    .unwrap();
    reject(
        "package main\ntype S struct {}\nfunc (value: *S) Run() {}\nfunc main() { var value: *S; _ = value.Run; }\n",
        None,
        "unknown struct field `Run`",
        "value.Run",
    );
}
