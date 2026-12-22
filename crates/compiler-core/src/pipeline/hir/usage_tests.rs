use crate::test_support::{compile, compile_files};

#[test]
fn plain_writes_do_not_read_bindings() {
    let failure = compile(
        "package main
var store: u32
func Use(value: u32) {
    var local: u32
    const never = 1
    local = 2
    value = 3
    store = 4
    f := func(argument: u32) { argument = 5 }
    _ = f
}
func main() {}
",
        None,
    )
    .unwrap_err();
    let messages = failure
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        [
            "unused package variable `store`",
            "unused parameter `value`",
            "unused local variable `local`",
            "unused local constant `never`",
            "unused parameter `argument`",
        ]
    );
}

#[test]
fn resolved_references_keep_only_rooted_declarations() {
    let source = "package main
const count = 2
type DataBlock [count]u32
var data: DataBlock
type device struct {}
type box struct { device }
func (receiver: device) get() -> u32 { return data[0] }
func get() -> u32 { var value: box; return value.get() }
func even() { odd() }
func odd() { even() }
func main() {
    data[0] += 3
    const offset: u32 = 4
    value := get
    var closure = func(_ : u32) -> u32 { return value() + offset }
    _ = closure
}
";
    let failure = compile(source, None).unwrap_err();
    let messages = failure
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        ["unused function `even`", "unused function `odd`"]
    );
    compile(
        &source.replace("data[0] += 3", "data[0] += 3; even()"),
        None,
    )
    .unwrap();
}

#[test]
fn imports_are_checked_per_item_and_source_file() {
    let files = [
        (
            "main.ond",
            "package main\nimport (model \"test/model\"; spare \"test/spare\";)\nfunc main(){ var _ : model.T }\n",
        ),
        (
            "other.ond",
            "package main\nimport model \"test/model\"\nfunc Exported() {}\n",
        ),
        ("model/model.ond", "package model\ntype T u32\n"),
        ("spare/spare.ond", "package spare\nfunc Exported() {}\n"),
    ];
    let failure = compile_files(&files).unwrap_err();
    let messages = failure
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();
    assert_eq!(messages, ["unused import `spare`", "unused import `model`"]);
}

#[test]
fn interface_requirements_are_exported() {
    let failure = compile(
        "package main\ntype Iface interface { hidden() }\nfunc main(){}\n",
        None,
    )
    .unwrap_err();
    assert_eq!(
        failure.diagnostics()[0].message,
        "interface method `hidden` must be exported"
    );
}

#[test]
fn an_inferred_private_type_keeps_its_operator_dependencies() {
    compile(
        "package main\nimport \"test/shared\"\nfunc main() { _ = shared.New() + (1 as u32) }\n",
        Some(
            "package shared
type hidden struct {}
func New() -> hidden { return hidden{} }
operator (receiver: hidden) +(_: u32) -> u32 { return helper() }
func helper() -> u32 { return 1 }
",
        ),
    )
    .unwrap();
}

#[test]
fn a_local_constant_in_a_type_expression_shadows_a_package_constant() {
    let failure = compile(
        "package main\nconst count = 2\nfunc main() { const count = 1; var _: [count]u32 }\n",
        None,
    )
    .unwrap_err();
    assert_eq!(failure.diagnostics().len(), 1);
    assert_eq!(
        failure.diagnostics()[0].message,
        "unused package constant `count`"
    );
}

#[test]
fn an_exported_operators_result_can_expose_another_operator() {
    let compilation = compile(
        "package main\nimport \"test/shared\"\nfunc main() { _ = (shared.Device{} + (0 as u32)) + (1 as u32) }\n",
        Some("package shared
type Device struct {}
type hidden struct {}
operator (receiver: Device) +(_: u32) -> hidden { return hidden{} }
operator (receiver: hidden) +(_: u32) -> u32 { return helper() }
func helper() -> u32 { return 1 }
"),
    ).unwrap();
    crate::SemanticCache::default()
        .validate(&compilation.loaded)
        .unwrap();
}
