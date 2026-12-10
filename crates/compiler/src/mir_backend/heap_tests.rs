use super::tests::{Fixture, execute_steps, run};

#[test]
fn managed_array_access_and_interior_identity() {
    run(
        r#"
func calc() -> u32 {
    var p = &[3]u32{1, 2, 3}
    var i: u32 = 1
    var element = &p[i]
    p[i] = 40
    *element += 2
    if element != &(*p)[i] || element == &p[0] || element == nil { return 0 }
    return p[i]
}"#,
        "calc()",
        42,
    );
}

#[test]
fn collector_reclaims_cycles_and_preserves_interior_and_global_roots() {
    let file = Fixture::new(
        r#"
package main
type Node struct { value:u32; edge:*Node; pad:[32]u32 }
var Global: [1]*Node
func create(value:u32) -> *Node {
    var p = &Node{value:value}
    p.edge = p
    return p
}
func fill(n:u32) {
    var i:u32
    for i < n {
        create(i)
        i += 1
    }
}
func preserve() -> u32 {
    var p = create(19)
    var interior = &p.value
    p = nil
    var callback:func(u32) = fill
    callback(480)
    return *interior + Global[0].edge.value
}

func main() {
    Global[0] = create(23)
    var value = preserve()
    unsafe { *(4294934608 as raw *u32) = value }
}
"#,
    );
    let image = crate::test_support::compile_image(&file.0).unwrap();
    assert_eq!(execute_steps(&image, 2_000_000), 42);
}

#[test]
fn escaping_loop_declarations_have_distinct_storage() {
    run(
        r#"
func calc() -> u32 {
    var destinations:[2]*u32
    var i:u32
    for i < 2 {
        var x:u32 = 20 + i
        destinations[i] = &x
        i += 1
    }
    if destinations[0] == destinations[1] { return 0 }
    return *destinations[0] + *destinations[1] + 1
}"#,
        "calc()",
        42,
    );
}

#[test]
fn cached_escape_summary_controls_cross_package_stack_borrows() {
    use crate::mir_backend::{codegen_artifacts, runtime::Helper};
    use std::collections::{BTreeMap, BTreeSet};

    let fixture =
        Fixture::new("package main\nimport \"test/borrow\"\nfunc main(){borrow.Get(&[1]u32{42})}");
    std::fs::create_dir(fixture.0.join("borrow")).unwrap();
    std::fs::write(
        fixture.0.join("borrow/source.ond"),
        "package borrow\nfunc Get(p:*[1]u32)->u32 { return p[0] }",
    )
    .unwrap();
    let project = fixture.core();
    let root = BTreeSet::from([String::from(".")]);
    let (_, summaries) = codegen_artifacts(&project, &root, None, &BTreeMap::new()).unwrap();
    let summary = summaries["test/borrow"].clone();
    assert_eq!(summary.noescape.values().next().unwrap(), &[0]);

    for understood in [true, false] {
        let mut incoming = summary.clone();
        if !understood {
            incoming.version += 1;
        }
        let cached = BTreeMap::from([(String::from("test/borrow"), Some(incoming))]);
        let (output, _) = codegen_artifacts(&project, &root, None, &cached).unwrap();
        assert_eq!(
            output.objects[0]
                .relocations
                .iter()
                .any(|reloc| reloc.target == Helper::GcAlloc.symbol()),
            !understood,
        );
    }
}

#[test]
fn collection_drops_a_projected_root_before_its_replacement() {
    let fixture = Fixture::new(
        r#"
package main
type Record struct { value:u32; padding:[32]u32 }
func create(value:u32) -> *Record { return &Record{value:value} }
func main() {
    var slots:[1]*Record
    slots[0] = create(19)
    slots[0] = create(42)
    var result = slots[0].value
    unsafe { *(4294934608 as raw *u32) = result }
}
"#,
    );
    let first = crate::test_support::compile_image(&fixture.0).unwrap();
    let block_size = 4 + 32 * 4 + 8;
    std::fs::write(
        fixture.0.join("ond.toml"),
        format!(
            "[project]\nname=\"test\"\n[target.kagura]\nstack=8192\nram={}\n",
            first.heap_base - 0x1000 + block_size + 8192
        ),
    )
    .unwrap();
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(image.stack_bottom - image.heap_base, block_size);
    assert_eq!(execute_steps(&image, 100_000), 42);
}
