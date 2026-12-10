# Managed referenceの適合case
<!-- ond-spec-id: conformance/cases/managed-reference -->

Ond Language v1、target `kagura-v1`、ABI `ond-kagura-v4`を適用する。\
定義元は[型](../../language/v1/types.md#nilとpointer)、[評価](../../language/v1/runtime-behavior.md#managed-reference)、[メモリ管理](../../language/v1/execution.md#メモリ管理)とする。\
各caseは独立したprojectで実行し、manifest、build、配置、memory初期状態、出力領域、正常終了の条件は[Kagura共通実行契約](./kagura-integers.md)に従う。

## 配列の参照と確保
<!-- ond-spec-id: conformance/managed-reference/array-and-allocation -->

`PTR-01.array-and-allocation`は次の全文を`main.ond`としてCoreで受理した後に実行する。\
OUTPUTの先頭6 wordが`[13, 7, 22, 2, 1, 1]`、終了通知が0になることを比較する。

```ond
package main
type Item struct { value: u32 }
type ZeroFields struct { first: [0]u8; marker: u8; second: [0]u8 }
var evaluations: u32
func evaluate(value: u32) -> u32 { evaluations += 1; return value }
func main() {
    var values = [2]u32{4, 11}
    var ref = &values
    var element = &ref[1]
    ref[1] += 2
    var first = &Item{value: evaluate(7)}
    var second = &Item{value: evaluate(22)}
    var zero: ZeroFields
    var missing: *Item
    var allocatedZero = &[0]u8{}
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = *element
        output[1] = first.value
        output[2] = second.value
        output[3] = evaluations
        if element == &(*ref)[1] && first != second && missing == nil && allocatedZero != nil { output[4] = 1 }
        if &zero.first != &zero.second { output[5] = 1 }
    }
}
```

## nilと範囲外のindex
<!-- ond-spec-id: conformance/managed-reference/checks -->

次の全文の`PTR`と`INDEX`を表の式へ置換し、それぞれ独立してbuildと実行を行う。\
各実行はtrapで停止し、OUTPUTの先頭2 wordと終了通知が`0xdeadbeef`を保持することを比較する。

```ond
package main
func main() {
    var array = [2]u32{8, 9}
    var missing: *[2]u32
    var i: u32 = INDEX
    var p = PTR
    var element = &p[i]
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = *element
        output[1] = 1
    }
}
```

| Case ID | PTR | INDEX | trapの原因 |
| --- | --- | --- | --- |
| PTR-01.nil-index | `missing` | `0` | nilの参照外し |
| PTR-01.bounds-index | `&array` | `2` | 配列の範囲外index |

## 論理source pathの先頭byte
<!-- ond-spec-id: conformance/managed-reference/this-file -->

`BI-03.this-file-first-byte`は次の全文をproject rootの`main.ond`に置く。\
Core受理後に実行し、先頭のOUTPUT wordがUTF-8の`m`を表す109、終了通知が0であることを照合する。

```ond
package main
func main() {
    var first = thisFile()[0]
    unsafe { *(536871168 as raw *u32) = first as u32 }
}
```
