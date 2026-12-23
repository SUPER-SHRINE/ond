//! Spec-tagged, bounded execution through MIR, linker and the actual Kagura CPU.
mod buffer;
mod combinations;
mod evaluation;
mod inline_asm;
mod method_values;
mod named_results;
mod narrow_f32_roundtrip;
mod numeric;
mod runner;

#[test]
fn here_location_reports_the_lexical_file_and_line() {
    let cases = include_str!("../../../../specs/ond/conformance/cases/boundaries-builtins.md")
        .replace("\r\n", "\n");
    let (_, section) = cases
        .split_once("<!-- ond-spec-id: conformance/cases/here-location -->")
        .unwrap();
    let (_, block) = section.split_once("\n```ond\n").unwrap();
    let (source, _) = block.split_once("\n```").unwrap();

    let image = runner::compile(&[("main.ond", source)]);
    runner::run(
        &image,
        runner::Case {
            id: "BI-05.here-location",
            specs: &["BI-05"],
            inputs: &[],
            output: &[1],
            end: runner::End::Return,
            steps: 2_000_000,
        },
    );
}
