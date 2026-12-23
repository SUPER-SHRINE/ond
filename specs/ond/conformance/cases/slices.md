# Sliceの適合case
<!-- ond-spec-id: conformance/cases/slices -->

Ond Language v1、target `kagura-v1`、ABI `ond-kagura-v4`を適用する。\
規範定義元は[Slice型](../../language/v1/types.md#slice)、[組み込み](../../language/v1/builtins.md#5-slice組み込み)、[評価](../../language/v1/runtime-behavior.md#slice-viewとappend)、[代入評価](../../language/v1/runtime-behavior.md#代入評価)とする。\
各caseは独立projectとし、共通manifest、build、memory初期状態、出力領域、停止条件は[Kagura共通実行契約](./kagura-integers.md)に従う。

## 生成、view、append
<!-- ond-spec-id: conformance/slices/operations -->

`SLICE-01.operations`は次のsourceを`main.ond`に置き、Coreで受理後に実行する。\
OUTPUT先頭14 wordが`[0, 0, 3, 1, 6, 6, 7, 4, 3, 99, 99, 2, 3, 0]`、終了通知が0となることを照合する。\
出力はzero初期化したslice要素、empty sliceのlength/capacity、slice growth後の元要素address、view capacity内でsourceとdestinationが重なるappendの結果を確認する。

```ond
package main
func main() {
    var empty = []u32{}
    var values = []u32{6, 7}
    var first = &values[0]
    values = append(values, 8)
    var spare = make([]u32, 0, 6)
    var full = append(spare, 1, 2, 3, 4)
    var dst = append(spare, 99)
    dst = append(dst, full[0:3]...)
    var zero = make([]u32, 1)
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = len(empty)
        output[1] = cap(empty)
        output[2] = len(values)
        if cap(values) >= len(values) { output[3] = 1 }
        output[4] = *first
        output[5] = values[0]
        output[6] = values[1]
        output[7] = len(dst)
        output[8] = cap(full[0:3])
        output[9] = dst[0]
        output[10] = dst[1]
        output[11] = dst[2]
        output[12] = dst[3]
        output[13] = zero[0]
    }
}
```

## Slice式の境界
<!-- ond-spec-id: conformance/slices/bound-syntax -->

式の構文は[式文法の`Slice`規則](../../language/v1/syntax.md#式)に従う。\
各caseは次のsource templateの`SLICE_EXPR`を表の式に置換した全文を`main.ond`として、[case共通契約](./README.md#入力と期待結果の読み方)の指定phaseで検査する。

```ond
package main
func main() {
    var s = []u32{1}
    _ = SLICE_EXPR
}
```

| Case ID | `SLICE_EXPR`の置換式 | Phase | 期待結果と原因位置 |
| --- | --- | --- | --- |
| SLICE-01.missing-lower-bound | `s[:1]` | Parse | reject。`main.ond`のslice式で下限の式が欠けている |
| SLICE-01.missing-upper-bound | `s[0:]` | Parse | reject。`main.ond`のslice式で上限の式が欠けている |
| SLICE-01.missing-both-bounds | `s[:]` | Parse | reject。`main.ond`のslice式で両境界の式が欠けている |
| SLICE-01.explicit-bounds | `s[0:len(s)]` | Core | accept |

## Core拒否
<!-- ond-spec-id: conformance/slices/static-rejections -->

各caseは次のsource templateの`INVALID`を表の式に置換した全文を`main.ond`としてCoreで検査する。\
置換した式が規範条件に反する位置でrejectされることを比較する。

```ond
package main
func main() {
    var values = []u32{}
    var other = []u32{1}
    INVALID
}
```

| Case ID | INVALIDの置換式 | 拒否理由 |
| --- | --- | --- |
| SLICE-01.nil | `values = nil` | slice型にnil値はない |
| SLICE-01.compare | `if values == other {}` | sliceの等値演算はない |
| SLICE-01.mixed-append | `values = append(values, 1, other...)` | 1回のappendで個別列とspreadを混在させている |
| SLICE-01.bad-capacity | `values = make([]u32, 3, 2)` | lengthがcapacityを超える |
