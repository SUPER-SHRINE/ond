use crate::{
    memory_test_vm::execute,
    mir,
    test_support::{compile, compile_files},
};

fn checked(source: &str) -> crate::Compilation {
    let compilation = compile(source, None).unwrap();
    mir::validate_project(&compilation.mir).unwrap();
    compilation
}

#[test]
fn globals_are_zeroed_or_initialized_from_compile_time_values() {
    let compilation = checked(
        r#"package main
type Pair struct { first: i32; second: i32; }
var Zero: i32
var Number = 9
var Values = Pair{first: 4, second: 5}
var Text = "abc"
func main() {_ = result }
func result() -> (i32, i32, i32, i32, u32) {
    return Zero, Number, Values.first, Values.second, len(Text)
}
"#,
    );
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [0, 9, 4, 5, 3]
    );
    assert!(compilation.mir.initialization_order.is_empty());
    assert!(
        compilation
            .mir
            .packages
            .iter()
            .all(|package| package.initializer.is_none())
    );
}

#[test]
fn unsupported_global_initializers_are_rejected() {
    for declaration in [
        "var Value = create()",
        "var A = 1\nvar B = A",
        "var A, B = pair()",
        "var Items = [1]i32{create()}",
        "var Items = []i32{create()}",
        "var Items = append([]u32{}, 1)",
        "var N: u32 = 1\nvar Items = make([]u32, N)",
        "var N: u32 = 1\nvar Items = make(map[u32]u32, N)",
        "var Data: [3]u32\nvar N: u32 = 1\nvar Value = &Data[N]",
        "var Data: [3]u32\nvar Value = &Data[3]",
        "var Data = []u32{1}\nvar Value = &Data[0]",
        "var Data = &[3]u32{}\nvar Value = &Data[1]",
        "const Data = [3]u32{}\nvar Value = &Data[1]",
        "type Inner struct { X: u32 }\ntype Outer struct { Inner }\nvar Data: Outer\nvar Value = &Data.X",
        "var Value = &[]u32{1}",
        "var Value = make([]u32, 2, 1)",
        "var Value = make(map[u32]u32, 1 as i32)",
        "const Value = &[1]u8{}",
        "var A = &B\nvar B = &A",
        "var Data = [2]u32{len([1]bool{false && effect()}): 21}",
        "var Flag = true\nvar Data = &[2]u32{len([1]bool{false && Flag}): 21}",
        "type Node struct { Next: *Node }\nvar Root = Node{Next: &Root.Next}",
    ] {
        let source = format!(
            "package main\n{declaration}\nfunc create() -> i32 {{ return 1; }}\nfunc pair() -> (i32, i32) {{ return 1, 2; }}\nfunc effect() -> bool {{ return true; }}\nfunc main() {{}}\n"
        );
        let error = compile(&source, None).unwrap_err();
        assert!(
            error.diagnostics().iter().any(|diagnostic| {
                let span = diagnostic.primary.span;
                span.start >= "package main\n".len()
                    && span.end <= "package main\n".len() + declaration.len()
            }),
            "{declaration}: {error:?}"
        );
    }
}

#[test]
fn array_lengths_reject_mutable_global_reads_before_resolving_their_types() {
    for (declarations, references) in [
        ("var Ref = &A\nvar A = [len(A)]u8{}", &["A"][..]),
        ("type Row [len(A)]u32\nvar A = Row{}", &["A"][..]),
        ("var A = make([][len(A)]u32, 1)", &["A"][..]),
        (
            "var A = [len(B)]u8{}\nvar B = [len(A)]u8{}",
            &["B", "A"][..],
        ),
    ] {
        let source = format!("package main\n{declarations}\nfunc main() {{}}\n");
        let error = compile(&source, None).unwrap_err();
        for &reference in references {
            assert!(
                error.diagnostics().iter().any(|diagnostic| {
                    let span = diagnostic.primary.span;
                    diagnostic
                        .message
                        .contains("array length requires a compile-time value")
                        && source.get(span.start..span.end) == Some(reference)
                }),
                "{declarations}: {error:?}"
            );
        }
    }
}

#[test]
fn global_addresses_preserve_constant_array_lengths() {
    let compilation = checked(
        r#"package main
const Count = len("ab")
type Row [Count]u32
var Ref = &Data[Count - 1]
var Data = Row{17, 29}
func main() { _ = result }
func result() -> (u32, u32) {
    const LocalCount = len("abc")
    var Local: [LocalCount]u32
    return *Ref, len(Local)
}
"#,
    );
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [29, 3]
    );
}

#[test]
fn package_initializers_resolve_recursive_addresses_from_literal_types() {
    let compilation = checked(
        r#"package main
type Node struct { Next: *Node; Value: u32 }
const Index: u32 = 2
var Root = Node{Next: &Root, Value: 17}
var First = Node{Next: &Second, Value: 19}
var Second = Node{Next: &First, Value: 23}
var Fixed = [1]Node{Node{Next: &Fixed[0], Value: 29}}
var Inferred = [...]Node{Index: Node{Next: &Inferred[Index], Value: 31}}
func main() { _ = result }
func result() -> (u32, u32, u32, u32, u32, u32) {
    return Root.Next.Value, First.Next.Value, Second.Next.Value, Fixed[0].Next.Value, Inferred[Index].Next.Value, len(Inferred)
}
"#,
    );
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [17, 23, 19, 29, 31, 3]
    );
}

#[test]
fn package_initializers_construct_nested_literals_and_forward_addresses() {
    let compilation = checked(
        r#"package main
type Point struct { Value: u32 }
type Data struct { Points: [2]*Point; Stored: [3]u32 }
const Tail: u32 = 2
var Forward, Number = &Number, 13 as u32
var Reference = &Record.Stored[Tail]
var Record = Data{Points: [2]*Point{&Point{Value: 3}, &Point{Value: 5}}, Stored: [3]u32{7, 9, 11}}
var Pointer = &[3]u32{17, 19, 23}
func main() { _ = result }
func result() -> (u32, u32, u32, u32, u32) {
    return *Forward, *Reference, Record.Points[0].Value, Record.Points[1].Value, Pointer[Tail]
}
"#,
    );
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [13, 11, 3, 5, 23]
    );
    assert!(compilation.mir.packages[0].initializer.is_some());
}

#[test]
fn package_initializers_use_imported_global_addresses() {
    let compilation = compile(
        r#"package main
import "test/shared"
var Pointer = &shared.Globals.Values[1]
func main() { _ = result }
func result() -> (u32, u32) { return *Pointer, *shared.Ref }
"#,
        Some(
            r#"package shared
type Data struct { Values: [2]u32 }
var Ref = &Globals.Values[0]
var Globals = Data{Values: [2]u32{31, 37}}
"#,
        ),
    )
    .unwrap();
    mir::validate_project(&compilation.mir).unwrap();
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [37, 31]
    );
    let error = compile(
        "package main\nimport \"test/shared\"\nvar Value = &shared.Storage.private\nfunc main() {}\n",
        Some("package shared\ntype Data struct { private: u32 }\nvar Storage: Data\n"),
    ).unwrap_err();
    assert!(error.to_string().contains("not exported"));
}

#[test]
fn imported_globals_and_lexical_shadowing_work() {
    let compilation = compile(
        "package main\nimport \"test/shared\"\nvar Value = 1\nfunc main() {_ = result }\nfunc result() -> (i32, i32) {\nvar Value = 9\nshared.Value = Value\nreturn Value, shared.Value\n}\n",
        Some("package shared\nvar Value = 2\n"),
    )
    .unwrap();
    mir::validate_project(&compilation.mir).unwrap();
    assert_eq!(
        execute(&compilation.mir, "main.result", &[]).unwrap(),
        [9, 9]
    );
}

#[test]
fn global_type_errors_are_diagnosed() {
    for (declaration, expected) in [
        ("var A: i32 = true", "bool"),
        ("var A = Missing", "unknown identifier"),
        ("var A, B = 1", "value count mismatch"),
    ] {
        let source = format!("package main\n{declaration}\nfunc main() {{}}\n");
        let error = compile(&source, None).unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "{declaration}: {error}"
        );
        assert!(!error.diagnostics()[0].primary.span.is_synthetic());
    }
    assert!(compile("package main\nvar A: i32\nfunc main() {}\n", None).is_ok());
}

#[test]
fn validator_rejects_automatic_initialization_metadata_and_bad_imports() {
    let compilation = checked(
        "package main\nvar Value = 1\nfunc main() {_ = get }\nfunc get() -> i32 { return Value; }\n",
    );

    let mut bad = compilation.mir.clone();
    bad.initialization_order.push(bad.packages[0].id);
    assert!(
        mir::validate_project(&bad)
            .unwrap_err()
            .iter()
            .any(|error| error.message.contains("automatic package initialization"))
    );

    let mut bad = compilation.mir.clone();
    bad.packages[0].imports.push(crate::project::PackageId(999));
    assert!(
        mir::validate_project(&bad)
            .unwrap_err()
            .iter()
            .any(|error| error.message.contains("unknown imported package"))
    );

    let mut bad = compilation.mir.clone();
    bad.packages[0].globals.clear();
    assert!(
        mir::validate_project(&bad)
            .unwrap_err()
            .iter()
            .any(|error| error.message.contains("static type"))
    );
}

#[test]
fn disconnected_packages_need_no_startup_order() {
    let compilation = compile_files(&[
        (
            "main.ond",
            "package main\nimport \"test/used\"\nfunc main() { _ = used.Value }\n",
        ),
        ("used/a.ond", "package used\nvar Value = 1\n"),
        ("unused/a.ond", "package unused\nvar Value = 2\n"),
    ])
    .unwrap();
    assert!(compilation.mir.initialization_order.is_empty());
    mir::validate_project(&compilation.mir).unwrap();
}
