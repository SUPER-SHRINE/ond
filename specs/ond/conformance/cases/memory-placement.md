# Managed storageの生存期間
<!-- ond-spec-id: conformance/cases/memory-placement -->

要件は`MEM-05`、case IDは`MEM-05.cross-call-storage`とする。\
定義元は[storageの生存期間](../../language/v1/execution.md#メモリ管理)と[defer](../../language/v1/statements.md#defer)とする。

## 入力と初期状態
<!-- ond-spec-id: conformance/memory-placement/input -->

Ond Language v1、target `kagura-v1`、ABI `ond-kagura-v3`を適用する。\
manifest、build、LinkPlan、fresh RAM/CPU、OUTPUTと正常終了命令は[Kagura共通実行契約](./kagura-integers.md)に従う。\
依存projectを持たない`main.ond`の全文を次に示す。

```ond
package main
var Global: u32 = 3
var Escaped: *u32
var Child: *u32
var Trace: u32
func nested(parent: *u32) {
    var child: u32 = 11
    Child = &child
    defer {
        *Child += 1
        Trace = Trace * 10 + 2
    }
    *parent += child
    Trace = Trace * 10 + 1
}
func visit() -> u32 {
    var local: u32 = 7
    Escaped = &local
    defer {
        *Escaped += 1
        Trace = Trace * 10 + 4
    }
    nested(&local)
    Trace = Trace * 10 + 3
    return local
}
func main() {
    var result = visit()
    var global = &Global
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = result
        output[1] = *Escaped
        output[2] = *Child
        output[3] = Trace
        output[4] = *global
    }
}
```

## 操作と比較
<!-- ond-spec-id: conformance/memory-placement/observations -->

Core受理後にbuildとlinkを成功させ、完了したOUTPUTの先頭5 wordが`[18, 19, 12, 1234, 3]`になることを比較する。\
命令上限は200,000とし、終了通知、SPとcallee-save registerの復元は共通契約に従う。\
`visit`の戻り値はdeferより先に確定し、deferは保存済みの参照を通じてそのstorageの値を19へ更新する。\
`main`では各関数の終了後に両参照先を読み、deferで更新した値を観測する。
