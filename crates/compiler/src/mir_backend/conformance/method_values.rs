use super::runner::{self, Case, End};

#[test]
fn method_value_conformance() {
    let specification = include_str!("../../../../../specs/ond/conformance/cases/composition.md")
        .replace("\r\n", "\n");
    for (section, case) in [
        (
            "method-value-capture",
            Case {
                id: "CALL-05.capture",
                specs: &["CALL-05"],
                inputs: &[],
                output: &[1, 3, 3, 7, 7, 7, 9, 11, 2, 10, 7, 0, 1, runner::SENTINEL],
                end: End::Return,
                steps: 2_000_000,
            },
        ),
        (
            "method-value-nil-interface",
            Case {
                id: "CALL-05.nil-interface",
                specs: &["CALL-05"],
                inputs: &[],
                output: &[1, 42, runner::SENTINEL],
                end: End::Fault(kagura::FaultCode::InvalidInstruction),
                steps: 2_000_000,
            },
        ),
    ] {
        let (_, block) = specification
            .split_once(&format!(
                "<!-- ond-spec-id: conformance/composition/{section} -->"
            ))
            .unwrap();
        let (_, source) = block.split_once("\n```ond\n").unwrap();
        let (source, _) = source.split_once("\n```").unwrap();
        runner::run(&runner::compile(&[("main.ond", source)]), case);
    }
}
