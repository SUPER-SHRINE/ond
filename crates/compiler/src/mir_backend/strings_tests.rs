use super::tests::{Fixture, execute_steps, run};

#[test]
fn strings_use_byte_ranges_and_copy_slice_conversions() {
    run(
        r#"
const Mixed = "\xff\000" + "音"
const Last = Mixed[4]
const Range = Mixed[1:3]
const Count = len(Mixed)
const Equal = Range == "\000\xe9"
var Global = Mixed
func memory(input:string) -> (string, u32, u32) {
    return input[1:3], len(input), sizeof(string)
}
func calc() -> u32 {
    var empty:string
    var dynamic = Global
    var direct = dynamic
    direct += "\xfe"
    var bytes = direct as []u8
    var index:u32 = 2
    var saved = bytes[1:4] as string
    bytes[index] = 1
    var converted = bytes as string
    var part, total, size = memory(direct)
    if empty != "" || len(empty) != 0 || len(empty as []u8) != 0 { return 1 }
    if !Equal || Last != 179 || Count != 5 || total != 6 || size != 12 { return 2 }
    if part != Range || part[0] != 0 || part[1] != 233 { return 3 }
    if saved != "\000\xe9\x9f" || converted == direct || len(converted) != 6 { return 4 }
    if direct[index] != 233 || bytes[index] != 1 || converted[index] != 1 { return 5 }
    if "suffix" == "suffiy" || direct == saved { return 6 }
    return 42
}"#,
        "calc()",
        42,
    );
}

#[test]
fn strings_trace_storage_of_live_views_during_collection() {
    let fixture = Fixture::new(
        r#"
package main
type Box struct { Text: string }
var Root:Box
func create() {
    var bytes = []u8{42, 99}
    var tail = bytes as string
    Root.Text = ("q" + tail)[1:2]
}
func main() {
    create()
    var count:u32
    for count < 500 {
        _ = make([]u8, 144)
        count += 1
    }
    var local = Root.Text
    Root.Text = ""
    count = 0
    for count < 500 {
        _ = make([]u8, 144)
        count += 1
    }
    unsafe { *(4294934608 as raw *u32) = local[0] as u32 }
}"#,
    );
    let image = crate::test_support::compile_image(&fixture.0).unwrap();
    assert_eq!(execute_steps(&image, 6_000_000), 42);
}
