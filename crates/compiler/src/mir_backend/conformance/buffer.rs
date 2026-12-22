use super::runner::{Case, End, SENTINEL, project, run};
use kagura::FaultCode;

const CASES: &str = include_str!("../../../../../specs/ond/conformance/cases/buffer.md");

fn compile_case(section: &str) -> crate::linker::LinkedImage {
    let document = CASES.replace("\r\n", "\n");
    let (_, body) = document.split_once(section).unwrap();
    let (_, block) = body.split_once("\n```ond\n").unwrap();
    let (source, _) = block.split_once("\n```").unwrap();
    let target = crate::ProjectConfig {
        ram_size: 96 * 1024,
        stack_size: 8 * 1024,
    };
    crate::test_support::build_image(&project(&[("main.ond", source)]), target).unwrap()
}

#[test]
fn buffer_access_conformance() {
    let image = compile_case("<!-- ond-spec-id: conformance/cases/buffer-access -->");
    let fault = End::Fault(FaultCode::InvalidInstruction);
    for (input, (id, output, end)) in [
        ("BUF-01.shared", [0, 42], End::Return),
        ("BUF-01.zero-index", [0, SENTINEL], fault.clone()),
        ("BUF-01.zero-raw", [0, SENTINEL], fault.clone()),
        ("BUF-01.bounds", [0, SENTINEL], fault.clone()),
        ("BUF-01.deferred-free", [0, SENTINEL], fault.clone()),
        ("BUF-01.double-free", [0, SENTINEL], fault.clone()),
        ("BUF-01.freed-raw", [0, SENTINEL], fault.clone()),
        ("BUF-01.freed-read", [0, SENTINEL], fault.clone()),
        ("BUF-01.rhs-frees-assignment", [123, 9], fault.clone()),
        ("BUF-01.rhs-frees-compound", [123, SENTINEL], fault.clone()),
        ("BUF-01.allocation-overflow", [0, SENTINEL], fault.clone()),
        ("BUF-01.reuse-after-free", [0, 42], fault),
    ]
    .into_iter()
    .enumerate()
    {
        run(
            &image,
            Case {
                id,
                specs: &["BUF-01"],
                inputs: &[input as u32],
                output: &output,
                end,
                steps: 2_000_000,
            },
        );
    }
}

#[test]
fn buffer_pressure_conformance() {
    let image = compile_case("<!-- ond-spec-id: conformance/cases/buffer-pressure -->");
    for (input, id, output, end) in [
        (0, "BUF-01.reachable-pressure", 42, End::Return),
        (
            1,
            "BUF-01.unreachable-manual",
            1,
            End::Fault(FaultCode::InvalidInstruction),
        ),
    ] {
        run(
            &image,
            Case {
                id,
                specs: &["BUF-01"],
                inputs: &[input],
                output: &[output, SENTINEL],
                end,
                steps: 2_000_000,
            },
        );
    }
}
