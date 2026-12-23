use super::{FileId, format_source};

fn check(input: &str, expected: &str) {
    let formatted = format_source(FileId(0), input).unwrap();
    assert_eq!(formatted, expected);
    assert_eq!(format_source(FileId(0), &formatted).unwrap(), formatted);
}

#[test]
fn collection_iteration_reserves_in_as_a_keyword() {
    assert!(format_source(FileId(0), "package main\nvar in:u32\n").is_err());
    assert!(format_source(FileId(0), "package main\nvar input:u32\n").is_ok());
}

#[test]
fn formats_collection_iteration_headers() {
    check(
        "package main\nfunc f(){for x,i in [2]u32{1,2} {_ = x+i};for _,v in m {_=v}}",
        "package main\nfunc f() {\n    for x, i in [2]u32{1, 2} {\n        _ = x + i\n    }\n    for _, v in m {\n        _ = v\n    }\n}\n",
    );
}

#[test]
fn formats_map_literals_and_keeps_map_indexing_in_control_headers() {
    check(
        "package main\ntype Table map[u32]u32\nfunc main(){map:=[1]u32{1};i:=0;j:=1;switch map[i]*j{case 1: return}; for k,v in Table{1:2}{_=k;_=v}; _=map[string]u32{\"one\":1}}",
        concat!(
            "package main\n",
            "type Table map[u32]u32\n",
            "func main() {\n",
            "    map := [1]u32{1}\n",
            "    i := 0\n",
            "    j := 1\n",
            "    switch map[i] * j {\n",
            "        case 1:\n",
            "            return\n",
            "    }\n",
            "    for k, v in Table{1: 2} {\n",
            "        _ = k\n",
            "        _ = v\n",
            "    }\n",
            "    _ = map[string]u32{\"one\": 1}\n",
            "}\n",
        ),
    );
}

#[test]
fn formats_named_result_types_with_the_binding_colon() {
    check(
        "package main\nfunc plain()->(value:u32){return value}\n",
        "package main\nfunc plain() -> (value: u32) {\n    return value\n}\n",
    );
}

#[test]
fn groups_and_aligns_declarations_in_syntax_only_source() {
    check(
        r#"package sample
import z "\x7a" // z stays with its path
import a `a` // a

const x:i32=0x02// first
const longer:i64=3// second
var x=unresolved()
var y=1
type Shape struct{X:i32;LongName:string}
type Other i32
func work(a: i32,b: string,)->(i32,string,) { value:=Shape{X:1,LongName:"x",};missing(a,b) }
"#,
        r#"package sample
import (
    a `a` // a
    z "\x7a" // z stays with its path
)

const (
    x:      i32 = 0x02 // first
    longer: i64 = 3    // second
)
var (
    x = unresolved()
    y = 1
)
type Shape struct {
    X:        i32
    LongName: string
}
type Other i32
func work(
    a: i32,
    b: string,
) -> (
    i32,
    string,
) {
    value := Shape{
        X:        1,
        LongName: "x",
    }
    missing(a, b)
}
"#,
    );
}

#[test]
fn preserves_role_blocks_control_separators_and_asm_trivia() {
    check(
        "package main\r\nrole test,debug { import \"z\"; import \"a\" };\r\n\
         func test(){;;var raw=`one\r\n  two`;if ; yes {; }else{ missing(( // argument\n- -x)) };\n\
         for ; i<2;i++ {asm(r0<-i,r1<->o) { ADD r0,r1,r2,-0x1 //  instruction\n\
         loop:; JZ r0,r0,loop // branch\n}};switch x{case 1: // case\n missing();default: return}}\n",
        concat!(
            "package main\nrole test, debug {\n    import (\n        \"a\"\n        \"z\"\n    )\n}\n",
            "func test() {\n    var raw = `one\r\n  two`\n    if ; yes {} else {\n        missing(\n",
            "            ( // argument\n                - -x),\n        )\n    }\n",
            "    for ; i < 2; i++ {\n        asm(r0 <- i, r1 <-> o) {\n",
            "            ADD r0, r1, r2, -0x1 //  instruction\n            loop:\n",
            "            JZ r0, r0, loop      // branch\n        }\n    }\n",
            "    switch x {\n        case 1: // case\n            missing()\n        default:\n            return\n    }\n}\n",
        ),
    );
}

#[test]
fn emits_header_semicolons_before_trailing_comments() {
    check(
        "package main\nfunc f(){ if ok:=true // if-init\n ok {}\nfor i:=0 // for-init\n i<2 // condition\n i++ {} }",
        concat!(
            "package main\nfunc f() {\n",
            "    if ok := true; // if-init\n    ok {}\n",
            "    for i := 0; // for-init\n    i < 2; // condition\n    i++ {}\n",
            "}\n",
        ),
    );
}

#[test]
fn keeps_group_delimiter_comments_and_resets_alignment_after_standalone_comments() {
    check(
        concat!(
            "package p\nvar ( // group info\n",
            "longname: Type=1\n",
            "// second section\nx: T=2\nzz: T=3\n",
            "\n// closing note\n)\nvar next=0",
        ),
        concat!(
            "package p\nvar ( // group info\n",
            "    longname: Type = 1\n",
            "    // second section\n    x:  T = 2\n    zz: T = 3\n",
            "\n    // closing note\n)\nvar next = 0\n",
        ),
    );
}

#[test]
fn syntax_error_reports_original_source_location() {
    let file = FileId(7);
    let source = "package main\nfunc main( {";
    let diagnostic = format_source(file, source)
        .unwrap_err()
        .into_vec()
        .remove(0);
    assert_eq!(diagnostic.primary.span.file, file);
    assert_eq!(&source[diagnostic.primary.span.start..], "{");
}
