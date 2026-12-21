# Kagura回帰の外部観測
<!-- ond-spec-id: conformance/cases/kagura-regression-observations -->

適用版、manifest、section load、register初期値、正常終了命令と判定手順は[整数実行の共通契約](./kagura-integers.md)に従う。\
本書のLinkPlanは`read_only=null`、memory base=`0x1000`、memory size=`0x10000`、stack size=`0x2000`とし、SP初期値=`0x11000`、stack bottom=`0xf000`へ読み替える。\
OUTPUTは`0xffff8050`から16byteの読み書き可能なzero初期化領域、EXITは`0xffff8040`から4byteで初期値SENTINELとする。\
正常時はEXIT=0、SPとcallee-save registerの初期値保持、OUTPUTの表のu32値を比較する。\
CPU命令上限は200,000とし、各入力はfresh machineで実行する。

## Bounds失敗と後続write
<!-- ond-spec-id: conformance/kagura-regression/bounds-before-write -->

要件は`MEM-03`であり、次の`main.ond`を実行する。\
期待は20,000命令以内のInvalidInstruction fault、EXITのSENTINEL保持、OUTPUT=0の保持である。

```ond
package main
func set(i:u32){var a=[2]u8{1,2};a[i]=99;unsafe{*(4294934608 as raw *u32) = 123}}
func main(){set(2)}
```

## 静的byte storageの読取り
<!-- ond-spec-id: conformance/kagura-regression/static-storage -->

要件は`OUT-01`であり、規範定義元は[文字列と定数storage](../../language/v1/expressions.md#文字列リテラル)、[宣言](../../language/v1/declarations.md#宣言)、[data layout](../../targets/kagura-v1/machine.md#5-data-layout)とする。\
各行は`main.ond`の全sourceであり、OUTPUTをu32として比較する。

| main.ond | OUTPUT |
| --- | --- |
| <code>package main<br>const Message=&quot;abc&quot;<br>func text()-&gt;string{return Message}<br>func calc()-&gt;u32{var s=text();return s[0] as u32*10000+s[1] as u32*100+s[2] as u32}<br>func main(){unsafe{*(4294934608 as raw *u32)=calc()}}<br></code> | 979899 |
| <code>package main<br>const Data=[3]u16{10,20,30}<br>func data()-&gt;*[3]u16{return &amp;Data}<br>func calc()-&gt;u32{var p=data();return Data[1] as u32+p[2] as u32}<br>func main(){unsafe{*(4294934608 as raw *u32)=calc()}}<br></code> | 50 |

同じ文字列入力では、Coreで`Message`の型を`string`、論理値をbytes `61 62 63`と比較する。Kagura Objectでは文字列descriptorのbase relocationが示す読み取り専用実体を特定し、その指定範囲がこの3 byte列と一致することを照合する。

## Managed referenceによるグローバル配列の走査
<!-- ond-spec-id: conformance/kagura-regression/managed-array-loop -->

要件は`PTR-01`、`FAULT-01`とし、[managed reference](../../language/v1/runtime-behavior.md#managed-reference)と[対象fault](../../targets/kagura-v1/machine.md#faultと観測結果)を定義元とする。\
次の`main.ond`を通常コンパイルし、本書の共通条件で実行する。\
初期状態の`Data`は全要素が0であり、正常終了時はOUTPUT=10、`Data`は先頭から`[1, 3, 6, 10]`とする。

```ond
package main
var Data: [4]u32
func visit() -> u32 {
    var p = &Data
    var sum: u32
    for i := 0 as u32; i < 4; i += 1 {
        var old = p[i]
        p[i] = old + 1
        sum = sum + p[i] + i
        p[i] = sum
    }
    return sum
}
func main() { unsafe { *(4294934608 as raw *u32) = visit() } }
```

fault付き検査では、`main.Data`の先頭要素への2回目の32-bit readをbusで拒否する。\
期待する停止は`BUS_FAULT`、debug operationは`MemoryRead`、source位置は`sum = sum + p[i] + i`の`p[i]`。\
停止までの対象accessは先頭要素のread、値1のwrite、拒否されるreadの順とする。\
停止時は`Data=[1, 0, 0, 0]`、OUTPUT=0、EXITはSENTINELを保持する。

## Layoutの実装追跡と外部case
<!-- ond-spec-id: conformance/kagura-regression/layout-tracking -->

外部のlayout値は[Data Layout](../../targets/kagura-v1/machine.md#5-data-layout)、ABIは[引数](../../targets/kagura-v1/abi.md#4-arguments)と[戻り値](../../targets/kagura-v1/abi.md#5-return-values)、local storageの寿命と配置のcaseは[MEM-05](./memory-placement.md)を参照する。\
外部のglobal値と初期化は[global入力](./regression-observations.md#globals_are_zeroed_or_initialized_from_compile_time_values)、Object条件は[成果物](../../artifacts.md#object)を定義元とする。\
実装検査IDのscopeと対応規範は[Sourceとの管理境界](../../../../AGENTS.md#sourceとの管理境界)に記す。

## パッケージ初期化後の格納先と参照
<!-- ond-spec-id: conformance/kagura-regression/package-variables-storage -->

要件は`INIT-02`とし、[初期値の規則](../../language/v1/execution.md#パッケージレベルの変数の初期値)、[data layout](../../targets/kagura-v1/machine.md#5-data-layout)、[Objectの配置](../../artifacts.md#object)を適用する。\
本書の共通条件で次の`main.ond`を実行し、正常終了、OUTPUTの先頭wordが41、以下の配置を比較する。

- `Ref`、`Root`、`ZeroA`、`ZeroB`、`Slice`、`Large`のsymbolはBssに属する
- `Ref`のbase wordは`Large`のsymbol address、offset wordは`4095 * 4`
- `Root`、`ZeroA`、`ZeroB`、`Slice`のbase wordはそれぞれheap範囲内

```ond
package main
type Empty struct {}
type Bundle struct { Items: []*[2]u32; Table: map[u32]u32 }
const N: u32 = 2
var Ref = &Large[4095]
var Root = &Bundle{Items: []*[2]u32{&[2]u32{7, 13}, &[2]u32{7, 13}}, Table: make(map[u32]u32, N)}
var ZeroA, ZeroB = &Empty{}, &Empty{}
var Slice = make([]u32, N, N + 2)
var Large = [4096]u32{4095: 19}
func main() {
    Root.Table[7] = Root.Items[0][1]
    Slice[0] = 3
    if Root.Items[0] == Root.Items[1] || ZeroA == nil || ZeroB == nil || ZeroA == ZeroB { return }
    unsafe { *(4294934608 as raw *u32) = *Ref + Root.Table[7] + Slice[0] + len(Slice) + cap(Slice) }
}
```

## パッケージ初期化中の確保失敗
<!-- ond-spec-id: conformance/kagura-regression/package-initialization-allocation-fault -->

要件は`INIT-01`と`INIT-02`であり、定義元は[初期化とエントリ](../../language/v1/execution.md#初期化とエントリ)および[heap allocator](../../targets/kagura-v1/machine.md#31-heap-allocator)とする。\
次の`main.ond`を共通条件で実行し、確保に必要な容量がheap範囲に収まらないためInvalidInstruction faultで停止することを確認する。\
停止時点で`Before`は17、`After`は0、OUTPUTの先頭wordは0、EXITはSENTINELとする。

```ond
package main
var Before: u32 = 17
var _ = &[65536]u32{}
var After: u32 = 41
func main() { unsafe { *(4294934608 as raw *u32) = 42 } }
```
