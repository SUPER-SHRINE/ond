# boundaries-builtinsの入力と期待値
<!-- ond-spec-id: conformance/cases/boundaries-builtins -->

builtinの型argument、引数個数と型、戻り値型の規則を各入力へ適用する。

規範定義元: [BI-01の定義元](../../language/v1/builtins.md#1-一覧)、[BI-02の定義元](../../language/v1/builtins.md#4-len)、[BI-03の定義元](../../language/v1/builtins.md#6-thisfile)。\
要件索引は[requirements](../requirements.md)、既存fixture宣言は[registry](../../../../crates/compiler-core/src/conformance/boundaries/builtins.rs)を参照する。

入力・phase・比較の共通条件は[case契約](./README.md#入力と期待結果の読み方)に従う。\
入力に関数 `test` がある行では、末尾の空の `main` を `func main() { _ = test }` に置換する。

| Case ID | 要件ID | 入力 | 仕様由来の期待結果 | Phase・原因位置 |
| --- | --- | --- | --- | --- |
| <code>len.arity.0</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len() }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>len.arity.2</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len(0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>len.arity.3</code> | `BI-02` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { len(0, 0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisFile.arity.1</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisFile(0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisFile.arity.2</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisFile(0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisFile.arity.3</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisFile(0, 0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisLine.arity.1</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisLine(0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisLine.arity.2</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisLine(0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>thisLine.arity.3</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() { thisLine(0, 0, 0) }<br>func main() {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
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
| <code>BI-03.this-file-result</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() -&gt; string { return thisFile() }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |
| <code>BI-03.this-line-result</code> | `BI-03` | <code>package main<br>type S struct { x: i32 }<br>type Count i32<br>func test() -&gt; u32 { return thisLine() }<br>func main() {}<br></code> | <code>accept; </code> | <code>Core; accept</code> |
