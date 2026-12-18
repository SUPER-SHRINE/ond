use super::runner::{self, Case, End};

#[test]
fn named_results_read_after_defer_and_use_the_regular_call_abi() {
    let cases = include_str!("../../../../../specs/ond/conformance/cases/string-lambda-defer.md")
        .replace("\r\n", "\n");
    let (_, section) = cases
        .split_once("<!-- ond-spec-id: conformance/string-lambda-defer/named-results -->")
        .unwrap();
    let (_, block) = section.split_once("\n```ond\n").unwrap();
    let (source, _) = block.split_once("\n```").unwrap();
    let image = runner::compile(&[("main.ond", source)]);
    runner::run(
        &image,
        Case {
            id: "CALL-04.results",
            specs: &["CALL-04", "DEFER-01"],
            inputs: &[],
            output: &[1234, 1, 0, 12, 5, 6, 6, runner::SENTINEL],
            end: End::Return,
            steps: 2_000_000,
        },
    );
}
