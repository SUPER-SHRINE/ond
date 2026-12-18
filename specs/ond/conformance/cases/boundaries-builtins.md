# boundaries-builtinsの入力と期待値
<!-- ond-spec-id: conformance/cases/boundaries-builtins -->

builtinの型argument、引数個数と型、戻り値型の規則を各入力へ適用する。

規範定義元: [BI-02の定義元](../../language/v1/builtins.md#4-len)、[BI-05の定義元](../../language/v1/builtins.md#6-here)。\
要件索引は[requirements](../requirements.md)、既存fixture宣言は[registry](../../../../crates/compiler-core/src/conformance/boundaries/builtins.rs)を参照する。

入力・phase・比較の共通条件は[case契約](./README.md#入力と期待結果の読み方)に従う。\
入力に関数 `test` がある行では、末尾の空の `main` を `func main() { _ = test }` に置換する。

| Case ID | 要件ID | 入力 | 仕様由来の期待結果 | Phase・原因位置 |
| --- | --- | --- | --- | --- |
| <code>len.arity.0</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len() }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>len.arity.2</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len(0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>len.arity.3</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len(0, 0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>here.arity.1</code> | `BI-05` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { here(0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>here.arity.2</code> | `BI-05` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { here(0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>here.arity.3</code> | `BI-05` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { here(0, 0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.0</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: u8) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.1</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: i8) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.2</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: u16) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.3</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: i16) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.4</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: u32) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.5</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: i32) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.6</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: f32) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.7</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: bool) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.8</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: *u8) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.9</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: *i32) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.10</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: func()) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.11</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: [2]i32) { len(src) }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |
| <code>builtin.len.type.12</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: S) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>builtin.len.type.13</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(src: Count) { len(src) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>BI-02.len-result</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test(s: [2]u8) -&gt; u32 { return len(s) }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |
| <code>BI-02.defined-array</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>type Array [2]i32<br>func test(s: Array) -&gt; u32 { return len(s) }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |
| <code>BI-05.here-result</code> | `BI-05` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() -&gt; string { return here() }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |

## hereの論理位置
<!-- ond-spec-id: conformance/cases/here-location -->

`BI-05.here-location`は次の全文をproject rootの`main.ond`に置く。Core受理後、[Kagura共通実行契約](./kagura-integers.md)に従い実行する。\
OUTPUTの先頭wordが1、終了通知が0であることを照合する。\
1は結果が論理source path `test/main.ond`と、10進数として6に等しい一続きのASCII数字列を含むことを示す。

```ond
package main
func locate() -> string {
    /*
       This comment occupies multiple source lines.
    */
    return here()
}
func containsPath(s: string) -> bool {
    var path = "test/main.ond"
    if len(s) < len(path) { return false }
    for i := 0 as u32; i <= len(s) - len(path); i += 1 {
        if s[i:i+len(path)] == path { return true }
    }
    return false
}
func isDigit(b: u8) -> bool { return b >= 48 && b <= 57 }
func containsLine(s: string) -> bool {
    var i: u32
    for i < len(s) {
        for i < len(s) && s[i] == 48 { i += 1 }
        if i < len(s) && s[i] == 54 &&
            (i + 1 == len(s) || !isDigit(s[i+1])) { return true }
        for i < len(s) && isDigit(s[i]) { i += 1 }
        if i < len(s) { i += 1 }
    }
    return false
}
func main() {
    var location = locate()
    var result: u32
    if containsPath(location) && containsLine(location) { result = 1 }
    unsafe { *(536871168 as raw *u32) = result }
}
```
