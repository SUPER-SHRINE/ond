use super::*;

pub(super) fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    for (name, arity, spec, message) in [
        ("len", 1, &["BI-02"][..], "len expects 1 argument"),
        ("here", 0, &["BI-05"][..], "here expects 0 arguments"),
    ] {
        for count in 0..=3 {
            if count == arity {
                continue;
            }
            let call = format!("{name}({})", vec!["0"; count].join(", "));
            rows.push(
                Row::new(
                    format!("{name}.arity.{count}"),
                    spec,
                    format!("func test() {{ {call} }}"),
                )
                .reject(message, call),
            );
        }
    }
    for (i, ty) in TYPES.iter().enumerate() {
        let row = Row::new(
            format!("builtin.len.type.{i}"),
            &["BI-02"],
            format!("func test(src: {ty}) {{ len(src) }}"),
        );
        rows.push(if *ty == "[2]i32" {
            row
        } else {
            row.reject("len requires an array", "len(src)")
        });
    }
    for (id, code) in [
        ("len-result", "func test(s: [2]u8) -> u32 { return len(s) }"),
        (
            "defined-array",
            "type Array [2]i32\nfunc test(s: Array) -> u32 { return len(s) }",
        ),
    ] {
        rows.push(Row::new(format!("BI-02.{id}"), &["BI-02"], code));
    }
    rows.push(Row::new(
        "BI-05.here-result",
        &["BI-05"],
        "func test() -> string { return here() }",
    ));
    rows
}
