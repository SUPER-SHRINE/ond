use super::{
    ordered_tests::{MapObservation, SENTINEL, observe_map_iteration},
    tests::{Fixture, execute},
    *,
};
use crate::{
    linker::{LinkPlan, LinkedOutput, link_objects_with_debug},
    program::ProgramMetadata,
};
use kagura::FaultCode;
use ond_protocol::debug::{DebugOperation, SourceLocation};

const INPUT: &str = r#"package main
func calc() -> u32 {
    var m = make(map[u32]u32)
    m[1] = 10
    m[2] = 32
    var total: u32 = 0
    for k in m {
        v, ok := m[k]
        if ok { total += v }
    }
    return total
}
func main() { unsafe { *(0xffff8050 as raw *u32) = calc() }; unsafe { *(0xffff8040 as raw *u32) = 0 } }
"#;
const LOOKUP: &str = "v, ok := m[k]\n        if ok { total += v }";
const EXPLICIT_EXIT: &str = "; unsafe { *(0xffff8040 as raw *u32) = 0 }";
const FULL_STACK: u32 = 1804;

struct Comparison {
    code: [CodegenOutput; 2],
    metadata: ProgramMetadata,
    rewrites: usize,
}

impl Comparison {
    fn compile(source: &str) -> Self {
        let fixture = Fixture::new(source);
        let compiled = crate::compile_project(&fixture.0)
            .unwrap_or_else(|error| panic!("{error:?}\n{source}"));
        let project = &compiled.mir;
        assert_eq!(*project, fixture.core());
        let paths = compiled
            .loaded
            .packages
            .iter()
            .flat_map(|p| p.files.iter().map(|id| (*id, "main.ond".to_owned())))
            .collect();
        let selected = project
            .packages
            .iter()
            .map(|p| p.logical_path.clone())
            .collect();
        let raw = codegen_selected_using(
            project,
            &selected,
            Some((&compiled.loaded.sources, &paths)),
            &BTreeMap::new(),
            function::lower_without_map_iteration_reuse,
        )
        .unwrap();
        Self {
            code: [
                runtime::supply_with_debug(raw.objects, raw.debug).unwrap(),
                CodegenOutput {
                    objects: compiled.objects,
                    debug: compiled.debug_objects,
                },
            ],
            metadata: ProgramMetadata::from_mir(project).unwrap(),
            rewrites: project
                .packages
                .iter()
                .flat_map(|p| &p.functions)
                .map(|f| map_iteration_reuse::plan(&project.types, f).len())
                .sum(),
        }
    }

    fn link(&self, stack_size: u32) -> [LinkedOutput; 2] {
        self.code.each_ref().map(|code| {
            let mut objects = vec![crate::test_support::startup_object(
                &self.metadata.initializers,
                &self.metadata.entry_symbol,
            )];
            objects.extend_from_slice(&code.objects);
            link_objects_with_debug(
                &objects,
                &code.debug,
                &LinkPlan {
                    read_only: None,
                    memory_base: 0x1000,
                    memory_size: 65536,
                    stack_size,
                    entry_symbol: "__ond.entry".into(),
                    heap_base_symbol: "__ond_heap_base".into(),
                    stack_bottom_symbol: "__ond_stack_bottom".into(),
                },
            )
            .unwrap()
        })
    }
}

fn fault_site(
    run: &MapObservation<'_>,
) -> (FaultCode, DebugOperation, Option<SourceLocation>, String) {
    let (code, _, range) = run.fault.unwrap();
    (
        code,
        range.operation,
        range.source.clone(),
        range.function.clone(),
    )
}

#[test]
fn map_iteration_reuse_reduces_text_and_steps_with_same_stack_boundary() {
    let comparison = Comparison::compile(INPUT);
    assert_eq!(comparison.rewrites, 1);
    let [before, after] = comparison.link(FULL_STACK);
    let text = |linked: &LinkedOutput| {
        linked
            .image
            .sections
            .iter()
            .filter(|s| s.kind == SectionKind::Text)
            .map(|s| s.data.len())
            .sum::<usize>()
    };
    let first = observe_map_iteration(&before, None);
    let second = observe_map_iteration(&after, None);
    for run in [&first, &second] {
        assert!(run.fault.is_none());
        assert_eq!((run.value, run.exit, run.peak), (42, 0, FULL_STACK));
    }
    assert!(text(&after) < text(&before));
    assert!(second.steps < first.steps);
    println!(
        "map iteration reuse Text {} -> {} B, steps {} -> {}, peak {} B, output {}",
        text(&before),
        text(&after),
        first.steps,
        second.steps,
        second.peak,
        second.value
    );

    let [first, second] = comparison
        .link(FULL_STACK - 4)
        .each_ref()
        .map(|linked| observe_map_iteration(linked, None))
        .map(|run| {
            assert_eq!((run.value, run.exit), (SENTINEL, SENTINEL));
            (run.steps, run.peak, fault_site(&run))
        });
    assert_eq!(first, second);
    assert_eq!(
        ((second.2).0, (second.2).1),
        (FaultCode::InvalidInstruction, DebugOperation::StackOverflow)
    );
    println!("stack at -4 B: {second:?}");
}

#[test]
fn map_iteration_reuse_preserves_first_read_fault_and_avoids_repeated_lookup_fault() {
    let linked = Comparison::compile(INPUT).link(FULL_STACK);
    let first = linked
        .each_ref()
        .map(|image| observe_map_iteration(image, Some(1)));
    for run in &first {
        let (code, pc, _) = run.fault.unwrap();
        assert_eq!(code, FaultCode::BusFault);
        assert_eq!(run.reads, [pc]);
        assert_eq!((run.value, run.exit), (SENTINEL, SENTINEL));
    }
    assert_eq!(fault_site(&first[0]), fault_site(&first[1]));

    let [before, after] = linked
        .each_ref()
        .map(|image| observe_map_iteration(image, Some(2)));
    let (code, pc, _) = before.fault.unwrap();
    assert_eq!(code, FaultCode::BusFault);
    assert_eq!(before.reads, [first[0].reads[0], pc]);
    assert_eq!((before.value, before.exit), (SENTINEL, SENTINEL));
    assert!(after.fault.is_none());
    assert_eq!(after.reads, first[1].reads);
    assert_eq!((after.value, after.exit), (42, 0));
}

#[test]
fn map_iteration_reuse_single_result_uses_the_copied_value() {
    let source = INPUT
        .replace(LOOKUP, "total += m[k]")
        .replace(EXPLICIT_EXIT, "");
    let comparison = Comparison::compile(&source);
    assert_eq!(comparison.rewrites, 1);
    for output in comparison.link(8192) {
        assert_eq!(execute(&output.image), 42);
    }
}

#[test]
fn map_iteration_reuse_handles_collisions_and_empty_map() {
    // Keys 1 and 16 both select bucket 1 with the default 16 buckets.
    for (source, expected) in [
        (INPUT.replace("m[2]", "m[16]"), 42),
        (INPUT.replace("    m[1] = 10\n    m[2] = 32\n", ""), 0),
    ] {
        let comparison = Comparison::compile(&source.replace(EXPLICIT_EXIT, ""));
        assert_eq!(comparison.rewrites, 1);
        for output in comparison.link(8192) {
            assert_eq!(execute(&output.image), expected);
        }
    }
}

#[test]
fn map_iteration_reuse_leaves_unproven_lookups_unchanged() {
    let keyed = INPUT
        .replace("map[u32]u32", "map[[1]u32]u32")
        .replace("m[1]", "m[[1]u32{1}]")
        .replace("m[2]", "m[[1]u32{2}]");
    let valued = INPUT
        .replace("map[u32]u32", "map[u32][1]u32")
        .replace("= 10", "= [1]u32{10}")
        .replace("= 32", "= [1]u32{32}")
        .replace("total += v", "total += v[0]");
    let managed = INPUT
        .replace("map[u32]u32", "map[u32]*u32")
        .replace("m[1] = 10", "var one:u32 = 10; m[1] = &one")
        .replace("m[2] = 32", "var two:u32 = 32; m[2] = &two")
        .replace("total += v", "total += *v");
    let float = INPUT
        .replace("map[u32]u32", "map[f32]u32")
        .replace("m[1] = 10", "var zero: f32; m[zero / zero] = 10");
    let argument = INPUT
        .replace(
            "calc() -> u32 {\n    var m = make(map[u32]u32)",
            "calc(m: map[u32]u32) -> u32 {",
        )
        .replace("= calc()", "= calc(make(map[u32]u32))");
    let aliased = INPUT
        .replace("for k in m {", "var alias = m; for k in m {")
        .replace(LOOKUP, &format!("if k == 1 {{ alias[k] = 20 }}; {LOOKUP}"));
    let other_map = INPUT
        .replace(
            "for k in m {",
            "var other = make(map[u32]u32); other[1] = 9; for k in m {",
        )
        .replace(LOOKUP, &LOOKUP.replace("m[k]", "other[k]"));
    for (source, expected) in [
        (
            INPUT.replace(LOOKUP, &format!("m[k] = m[k] + 1; {LOOKUP}")),
            44,
        ),
        (aliased, 52),
        (other_map, 9),
        (
            INPUT.replace(
                LOOKUP,
                &format!("_ = k; {}", LOOKUP.replace("m[k]", "m[1]")),
            ),
            20,
        ),
        (INPUT.replace(LOOKUP, &format!("m = nil; {LOOKUP}")), 0),
        (INPUT.replace(LOOKUP, &format!("k = 1; {LOOKUP}")), 20),
        (
            INPUT.replace(LOOKUP, &format!("var p = &k; *p = 1; {LOOKUP}")),
            20,
        ),
        (
            INPUT.replace(LOOKUP, &format!("noop(); {LOOKUP}")) + "func noop() {}\n",
            42,
        ),
        (argument, 42),
        (keyed, 42),
        (valued, 42),
        (managed, 42),
        (float, 32),
    ] {
        let comparison = Comparison::compile(&source.replace(EXPLICIT_EXIT, ""));
        assert_eq!(comparison.rewrites, 0, "{source}");
        let [before, after] = &comparison.code;
        assert_eq!(
            format!("{:?}", before.objects),
            format!("{:?}", after.objects)
        );
        assert_eq!(before.debug, after.debug);
        for output in comparison.link(8192) {
            assert_eq!(execute(&output.image), expected, "{source}");
        }
    }
}
