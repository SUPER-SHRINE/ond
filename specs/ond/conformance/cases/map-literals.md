# Mapリテラルの適合case
<!-- ond-spec-id: conformance/cases/map-literals -->

適用要件は`MAP-01`とする。対象版、source復元、Coreの観測操作と比較方法は[共通case契約](./README.md#入力と期待結果の読み方)に従う。\
規範定義元は[Mapリテラル](../../language/v1/types.md#mapリテラル)と[パッケージレベルの初期値](../../language/v1/execution.md#パッケージレベルの変数の初期値)とする。

## 生成と評価順
<!-- ond-spec-id: conformance/map-literals/evaluation -->

`MAP-01.evaluation`は次のsourceを`main.ond`に置き、Coreで受理後に[Kaguraの共通実行契約](./kagura-integers.md)に従って実行する。\
INPUTをすべて0とし、OUTPUT先頭6 wordが`[1234, 1, 42, 8, 1, 9]`、終了通知が0となることを照合する。

```ond
package main

type Table map[u32]map[string]*u32
var number: u32 = 8
var saved = Table{1: map[string]*u32{"x": &number},}
var order: u32

func mark(digit: u32, result: u32) -> u32 {
    order = order * 10 + digit
    return result
}

func main() {
    var nilMap: map[u32]u32
    if nilMap != nil { return }
    var first = map[u32]u32{}
    var second = map[u32]u32{}
    if first == nil || second == nil { return }
    first[0] = 9
    if len(second) != 0 { return }
    var map = map[u32]u32{mark(1, 0): mark(2, 7), mark(3, 0): mark(4, 42),}
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = order
        output[1] = len(map)
        output[2] = map[0]
        output[3] = *saved[1]["x"]
        output[4] = len(saved)
        output[5] = first[0]
    }
}
```

## 静的拒否
<!-- ond-spec-id: conformance/map-literals/static-rejections -->

各表の行を独立したcaseとする。1行目に`package main`を置き、続く行を各行の入力欄から復元する。\
すべてCoreで拒否し、原因位置が入力欄の該当式と対応することを照合する。

| Case ID | 入力 | 拒否理由 |
| --- | --- | --- |
| `MAP-01.missing-key` | <code>var Bad = map[u32]u32{1}<br>func main() {}</code> | 要素にkeyがない |
| `MAP-01.key-type` | <code>var Bad = map[u32]u32{1 as i32: 1}<br>func main() {}</code> | keyの型が`u32`と異なる |
| `MAP-01.value-type` | <code>var Bad = map[u32]u32{1: 1 as i32}<br>func main() {}</code> | valueの型が`u32`と異なる |
| `MAP-01.const-map` | <code>const Bad = map[u32]u32{}<br>func main() {}</code> | 定数の初期値にmapリテラルを使っている |
| `MAP-01.equal-integer` | <code>const Key: u32 = 2<br>func main() { var k: u32; _ = map[u32]u32{1 + 1: 3, k: 4, Key: 5} }</code> | `1 + 1`と`Key`が等しい定数key |
| `MAP-01.equal-string` | <code>var Bad = map[string]u32{"a" + "b": 1, "ab": 2}<br>func main() {}</code> | 2つの定数keyのbyte列が等しい |
| `MAP-01.equal-float` | <code>var Bad = map[f32]u32{0.0: 1, -0.0: 2}<br>func main() {}</code> | 定数keyの正のゼロと負のゼロが等しい |
| `MAP-01.equal-aggregate` | <code>type Key struct { X: f32; Y: u32 }<br>const A = Key{Y: 2}<br>func main() { _ = map[Key]u32{A: 1, Key{X: -0.0, Y: 2}: 2} }</code> | 型`Key`の2つの定数keyがfieldごとに等しい |
| `MAP-01.equal-skipped` | <code>func main() { _ = false &amp;&amp; len(map[u32]u32{1: 1, 1: 2}) == 0 }</code> | 短絡される式に等しい定数keyがある |
| `MAP-01.global-read` | <code>var Value: u32 = 1<br>var Bad = map[u32]u32{1: Value}<br>func main() {}</code> | package-levelの初期値で変数の値を読んでいる |
| `MAP-01.global-call` | <code>func key() -&gt; u32 { return 1 }<br>var Bad = map[u32]u32{key(): 1}<br>func main() {}</code> | package-levelの初期値で通常の関数を呼び出している |
