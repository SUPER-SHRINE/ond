# static-namesの入力と期待値
<!-- ond-spec-id: conformance/cases/static-names -->

bindingのscope開始点と一意性、shadowingとif/for scopeの可視範囲から結果を導く。

規範定義元: [NAME-01の定義元](../../language/v1/names-and-scopes.md#scopeとshadowing)、[NAME-02の定義元](../../language/v1/names-and-scopes.md#scopeとshadowing)。\
要件索引は[requirements](../requirements.md)、既存fixture宣言は[registry](../../../../crates/compiler-core/src/conformance/names.rs)を参照する。

入力・phase・比較の共通条件は[case契約](./README.md#入力と期待結果の読み方)に従う。

| Case ID | 要件ID | 入力 | 仕様由来の期待結果 | Phase・原因位置 |
| --- | --- | --- | --- | --- |
| <code>NAME-01.local_var_var</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { var Clash = 1; var Clash = 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.local_var_const</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { var Clash = 1; const Clash = 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.local_const_var</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { const Clash = 1; var Clash = 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.local_const_const</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { const Clash = 1; const Clash = 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.parameter_var</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test(Clash: i32) { var Clash = 1; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.parameter_const</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test(Clash: i32) { const Clash = 1; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.duplicate_parameter</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test(Clash: i32, Clash: i32) {}<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.duplicate_local_names</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { var Clash, Clash = 1, 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-01.duplicate_const_names</code> | `NAME-01` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { const Clash, Clash = 1, 2; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.var_self</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { var Fresh = Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.var_simultaneous</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { var Fresh, Other = 1, Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.const_simultaneous</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { const Fresh, Other = 1, Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.short_simultaneous</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { Fresh, Other := 1, Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.block_outside</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { { var Fresh = 1; }; _ = Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.if_outside</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { if Fresh := true; Fresh {}; _ = Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.for_outside</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { for Fresh := 0; Fresh &lt; 1; Fresh = Fresh + 1 {}; _ = Fresh; }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.then_not_else</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { if true { var Fresh = 1; } else { _ = Fresh; } }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.for_body_not_post</code> | `NAME-02` | <code>main.ond:<br>package main<br>func main() {}<br>func test() { for i := 0; i &lt; 1; i = Fresh { var Fresh = 1; } }<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |
| <code>NAME-02.shadow_import_scalar</code> | `NAME-02` | <code>main.ond:<br>package main<br>import &quot;test/shared&quot;<br>func main() {}<br>func test() { var shared = 1; _ = shared.Exported; }<br><br>shared/a.ond:<br>package shared<br>const Exported = 7<br></code> | <code>compile error</code> | <code>Core; reject; 原因位置: main.ond</code> |

## 宣言の使用
<!-- ond-spec-id: conformance/cases/static-names-declaration-usage -->

要件は[NAME-04](../requirements.md)とし、[宣言の使用](../../language/v1/names-and-scopes.md#宣言の使用)を適用する。\
各行は既定manifestの独立projectとし、指定がないときは`main.ond`の先頭に`package main`を置く。\
Coreの成功、またはerrorの主位置が指定した宣言を指すことを比較する。

| Case ID | 残りのsource | 期待 |
| --- | --- | --- |
| NAME-04.write-only | `var storage: u32; func Use(value: u32) { var x: u32; x = 1; value = 2; storage = 3 }; func main() {}` | `storage`、`value`、`x`の宣言位置で拒否 |
| NAME-04.read-and-discard | `var storage: u32; func Use(_: u32) { var x: u32; x += 1; _ = storage }; func main() {}` | 受理 |
| NAME-04.unrooted-cycle | `func even() { odd() }; func odd() { even() }; func main() {}` | `even`と`odd`の宣言位置で拒否 |
| NAME-04.rooted-cycle | `func even() { odd() }; func odd() { even() }; func main() { _ = even }` | 受理 |
| NAME-04.const-scope-in-type | `const count = 2; func main() { const count = 1; var _: [count]u32 }` | package-levelの`count`の宣言位置で拒否 |

`NAME-04.import-per-file`の入力は、次の各行を対応するfileの内容とする。\
`other.ond`のimport項目ではaliasへの参照がなく、この項目の位置で拒否する。

| File | Source |
| --- | --- |
| `main.ond` | `package main; import model "test/model"; func main() { var _: model.T }` |
| `other.ond` | `package main; import model "test/model"; func Exported() {}` |
| `model/model.ond` | `package model; type T u32` |
