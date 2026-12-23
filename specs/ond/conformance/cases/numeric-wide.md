# 64 bit数値と固定小数点の適合case
<!-- ond-spec-id: conformance/cases/numeric-wide -->

適用版はOnd Language v1、target `kagura-v1`、ABI `ond-kagura-v4`とする。\
各code blockを独立したprojectの `main.ond` とし、manifestは[共通case契約](./README.md#入力と期待結果の読み方)に従う。\
Kagura実行では[整数実行vectorの配置と起動](./kagura-integers.md#kagura上の整数実行vector)を使う。\
このfamilyのRAMは `[0x1000,0x11000)`、stack sizeは `0x2000` とし、初期SPは `0x11000`、stack下限は `0xf000` とする。\
出力 `0xffff8050` は0、終了通知 `0xffff8040` は `0xdeadbeef` で初期化する。\
caseが変更する領域以外は共通初期状態とし、正常終了時はSPとcallee-save registerも初期値と照合する。\
正常終了を期待するcaseの `0xffff8050` は書込み可能な4 byteの出力領域とし、そこに書かれたu32を比較する。

## WIDE.integer
<!-- ond-spec-id: conformance/numeric-wide/integer -->

要件は `NUM-01`〜`NUM-05` と `CAST-02`。\
`maximum` の定数加算・減算の正確値は2^64−1となる。\
実行時の加算・減算・乗算は64 bitでwrapし、shift countの65は1になる。\
符号付き最小値の右shiftと余り、符号をまたぐ変換、および32 bit raw pointerを経由する変換が成立すると出力は1となる。

```ond
package main
const maximum: u64 = (18446744073709551615 + 1) - 1
func check(a: u64, b: i64, count: u32) -> u32 {
    if a + 1 != 0 || a * 2 != 18446744073709551614 { return 0 }
    if (a + 1) - 1 != a || a << count != 18446744073709551614 { return 0 }
    if b >> count != -4611686018427387904 || b % -1 != 0 { return 0 }
    if a / 3 != 6148914691236517205 || a % 3 != 0 { return 0 }
    if b / 3 != -3074457345618258602 || b % 3 != -2 { return 0 }
    if a & 0x8000000000000001 != 0x8000000000000001 { return 0 }
    var cross = count - 32
    var one = a / a
    if one << cross != 8589934592 || a >> cross != 2147483647 { return 0 }
    if b >> cross != -1073741824 { return 0 }
    if a as i64 != -1 || (a as i64) as u64 != a { return 0 }
    unsafe {
        var pointer = a as u32 as raw *u8
        var address = pointer as u32
        if address as u64 != 4294967295 || address as i64 != 4294967295 { return 0 }
    }
    return 1
}
func main() {
    unsafe { *(4294934608 as u32 as raw *u32) = check(maximum, -9223372036854775808, 65) }
}
```

## WIDE.float
<!-- ond-spec-id: conformance/numeric-wide/float -->

要件は`FP-01`、`FP-02`、`CAST-03`とする。\
linkで解決した`main.Seeds`の先頭からbinary64の3要素を、それぞれ`0x7fefffffffffffff`、`0x0000000000000001`、`0x7ff8000000000001`で初期化する。\
8 byteの各要素は[Data Layout](../../targets/kagura-v1/machine.md#5-data-layout)のlittle-endian表現で格納し、この初期化はsectionロードとzero初期化の完了後、entry実行前に行う。

正常終了時、出力は1となる。\
`main.Actual`の先頭から13個のbinary64格納bitsを、次の順にu64 little-endianとして照合する。

| 要素 | bits |
| --- | --- |
| 0 | `0x3fb999999999999a` |
| 1 | `0x3fb99999a0000000` |
| 2 | `0x3ff0000000000000` |
| 3 | `0x3ff0000000000000` |
| 4 | `0x7ff8000000000000` |
| 5 | `0x8000000000000000` |
| 6 | `0x3ff8000000000000` |
| 7 | `0x3fd5555555555555` |
| 8 | `0x3fe0000000000000` |
| 9 | `0x7ff0000000000000` |
| 10 | `0x0000000000000000` |
| 11 | `0x0000000000000001` |
| 12 | `0x7ff8000000000001` |

```ond
package main
var Seeds: [3]f64
var Actual: [13]f64
const halfSum: f64 = 1.0 + 0x1p-53
func check(a: f64, z: f64, narrow: f32) -> u32 {
    var nan = z / z
    if nan == nan || !(nan != nan) || nan < a || nan <= a || nan > a || nan >= a { return 0 }
    if (9007199254740993 as u64 as f64) as u64 != 9007199254740992 { return 0 }
    Actual = [13]f64{
        0.1 as f64, narrow as f64, a + 0x1p-53, halfSum, nan, -z,
        a * 1.5, a / 3, a - 0.5, Seeds[0] * 2, Seeds[1] * 0.5,
        0x1p-1074 as f64, Seeds[2],
    }
    return 1
}
func main() { unsafe { *(4294934608 as raw *u32) = check(1.0, 0.0, 0.1) } }
```

## WIDE.fixed
<!-- ond-spec-id: conformance/numeric-wide/fixed -->

要件は `FIX-01`、`CAST-03`。\
以下はquantizationの境界、正負のtie、演算ごとの丸め、格納整数幅を超える中間積、除算と余りの異なる丸め、数値型間の変換を照合する。\
`small` の定数積と同じ実行時積は、0.5刻みを偶数の0に丸めてから0と加える。\
固定小数点で表現できない商を持つ `minimum % -0x1p-32` の結果は0となる。\
すべて一致すると出力は1となる。

```ond
package main
const minimum: q32 = -2147483648.0
const small: q16 = (0x1p-16 * 0.5) + (0x1p-16 * 0.5)
func check(a: q32, b: q32, step: q16, f: f32) -> u32 {
    if (0x1p-17 as q16) != 0 || (0x3p-17 as q16) != 0x2p-16 { return 0 }
    if ((-0x3p-17) as q16) != -0x2p-16 || ((-32768.0) as q16) != -32768 { return 0 }
    if (0x1p-33 as q32) != 0 || ((-0x3p-33) as q32) != -0x2p-32 { return 0 }
    if small != 0 || step * 0.5 + step * 0.5 != 0 { return 0 }
    if a * b != 6 || a / b != 0xaaaaaaabp-32 { return 0 }
    if minimum != -2147483648.0 || minimum % -0x1p-32 != 0 { return 0 }
    var rem: q32 = 1.5
    rem %= -1
    if rem != 0.5 || (-rem - 1) % 1 != -0.5 { return 0 }
    rem++
    if rem != 1.5 || (-rem) as i32 != -1 || rem as f64 != 1.5 { return 0 }
    if (0.1 as q32) != 0x1999999ap-32 || (f as q32) != 0x199999a0p-32 { return 0 }
    if (rem as q16) != 1.5 || ((2 as i64) as q32) != 2 { return 0 }
    return 1
}
func main() { unsafe { *(4294934608 as raw *u32) = check(2, 3, 0x1p-16, 0.1) } }
```

## WIDE.fixed-bits
<!-- ond-spec-id: conformance/numeric-wide/fixed-bits -->

要件は `FIX-02`、`CAST-03`。\
Q16.16で-0.25と-2^-16の下位16 bitは、それぞれ`0xc000`と`0xffff`となる。\
それぞれの8 bit左シフトは192と255 + 255/256を表すため、整数と小数部は`(192, 0)`と`(255, 0.99609375)`になる。\
下のcaseでは、これらの値、32 bitと64 bitのシフトとマスク結果、各変換結果、複合代入での代入先評価回数を照合する。\
すべて一致すると正常終了し、出力は1となる。

```ond
package main
type Phase q16
type bits i32
const LowBit: i32 = -1
const Sign64: u64 = 0x8000000000000000
const Min64: q32 = Sign64 as bits q32
const Min32: q16 = LowBit as bits q16 << 31
const Shift32: q16 = Min32 << 33
const Shift64: i64 = (Min64 >> 65) as bits i64
const Max64: u64 = (^Min64) as bits u64
const Mask32: u32 = ((LowBit as bits q16) & 0x0000ffff) as bits u32
const DefaultBits: q16 = 1 as bits q16
const MaxWord: u32 = 0xffffffff
const Skipped: bool = false && ((MaxWord + 1) as bits q16 == 0)
var Calls: u32

func index() -> u32 { Calls += 1; return 0 }
func lookup(phase: q16) -> (u32, q16) {
    pos := (phase & 0xffff) << 8
    return pos as u32, pos & 0xffff
}
func check(phase: Phase, raw: i32, wide: u64, mask: u64, count: u32) -> u32 {
    if Shift32 != 0 || Shift64 != -4611686018427387904 || Max64 != 0x7fffffffffffffff || Mask32 != 0xffff || Skipped { return 0 }
    if DefaultBits != 0x1p-16 { return 0 }
    if (raw as bits * 3) as i32 != -3 { return 0 }
    var signed: i32 = phase as bits i32
    if signed != raw || (signed as bits Phase) != phase { return 0 }
    var right: Phase = phase >> count
    if right as bits u32 != 0xffffffff { return 0 }
    var mask32: u32 = 0x80000000
    var array = [1]Phase{phase}
    array[index()] &= mask32
    array[0] >>= count
    array[0] |= 0x40
    array[0] ^= 0x20
    array[0] &^= 0x10
    array[0] <<= count
    if Calls != 1 || array[0] as bits u32 != 0x800000c0 { return 0 }
    var q: q32 = wide as bits q32
    if q != Min64 || (q << count) as bits u64 != 0 || (q >> count) as bits i64 != Shift64 { return 0 }
    if (q >> 96) as bits u64 != 0xffffffff80000000 { return 0 }
    if ((^q) & mask) as bits u64 != 0x7fffffff00000001 || (q ^ mask) as bits u64 != 0x7fffffff00000001 { return 0 }
    if (q &^ mask) as bits u64 != 0 || (q | mask) as bits u64 != mask { return 0 }
    if (Shift64 as bits q32) != q >> count || q as i64 != -2147483648 { return 0 }
    var cross = q
    cross |= mask
    cross &= 0x8000000000000001
    cross ^= 1
    cross &^= 1
    cross >>= 96
    cross <<= 96
    if cross != q { return 0 }
    var integer, fraction = lookup(-0.25)
    if integer != 192 || fraction != 0 { return 0 }
    integer, fraction = lookup(raw as bits q16)
    if integer != 255 || fraction != 0.99609375 { return 0 }
    return 1
}
func main() { unsafe { *(4294934608 as raw *u32) = check((-0x1p-16) as Phase, -1, Sign64, 0xffffffff00000001, 65) } }
```

## WIDE.fault
<!-- ond-spec-id: conformance/numeric-wide/fault -->

要件は `NUM-04`、`FIX-01`、`CAST-03`、`BOUND-01`。\
`OPERATION`を表の各式へ置き換えて独立に実行する。\
各行は `InvalidInstruction` faultで停止する。\
停止時にはdebug operationを表と比較し、出力への書込みが1のままであることを確認する。

```ond
package main
func test(n: i64, divisor: i64, q: q16, zero: q16, v: f64, index: u64) {
    var array: [1]u8
    _ = n; _ = divisor; _ = q; _ = zero; _ = v; _ = index; _ = len(array)
    _ = OPERATION
}
func main() {
    unsafe { *(4294934608 as u32 as raw *u32) = 1 }
    test(-9223372036854775808, -1, -32768.0, 0, 1e300, 4294967296)
    unsafe { *(4294934608 as u32 as raw *u32) = 2 }
}
```

| 式 | debug operation |
| --- | --- |
| `n / divisor` | `SignedDivisionOverflow` |
| `n / (divisor + 1)` | `DivisionByZero` |
| `-q` | `FixedPointOverflow` |
| `q % zero` | `DivisionByZero` |
| `q / zero` | `DivisionByZero` |
| `v as f32` | `InvalidConversion` |
| `(v / 0) as q16` | `InvalidConversion` |
| `array[index]` | `BoundsCheck` |

## WIDE.reject
<!-- ond-spec-id: conformance/numeric-wide/reject -->

要件は `NUM-02`、`FIX-01`、`FIX-02`、`CAST-03`、`OP-01`、`ASM-02`、`NAME-03`。\
次のprojectはCoreで受理する。\
`DECLARATION` を表の各宣言へ置き換えると、記載された原因でCoreは拒否する。

```ond
package main
func main() {}
var ValidU: u64 = 1
var ValidI: i64 = -1
var ValidF: f64 = 0.1
var ValidQ: q16 = -32768.0
var ValidQ32: q32 = 1.0
// DECLARATION
```

| 宣言 | 原因 |
| --- | --- |
| `const value: u64 = 18446744073709551616` | 整数定数の範囲外 |
| `const value: q16 = 32768.0` | 丸めたリテラルの範囲外 |
| `const value: q16 = -((-32768.0) as q16)` | 定数単項演算の範囲外 |
| `const value: q16 = (1 as q16) % 0` | 固定小数点剰余の除数zero |
| `const value: f32 = (1e300 as f64) as f32` | 有限値を変換すると範囲外 |
| `func check(v: q16, n: u64) -> q16 { return v << n }` | シフト幅の型が`u32`と不一致 |
| `func check(v: q16, mask: i32) -> q16 { return v & mask }` | マスクの型が`u32`と不一致 |
| `func check(v: q32, mask: u32) -> q32 { v ^= mask; return v }` | 複合代入のマスクの型が`u64`と不一致 |
| `const value: q16 = (0 as q16) & 0x100000000` | マスクの値が`u32`の範囲外 |
| `const value: q16 = 2147483648 as bits q16` | 変換元の定数値が`i32`の範囲外 |
| `const value: u32 = (0 as q32) as bits u32` | 格納幅が不一致 |
| `const value: u32 = (0 as f32) as bits u32` | 再解釈の型の組が不成立 |
| `const value: bool = false && ((0 as f32) as bits q16 == 0)` | 短絡する右辺で再解釈の型の組が不成立 |
| `var q16:i32=0` | 組み込み型名のbinding |
| `func check(v: u64) { unsafe { asm (r1 <- v) { ADD r0, r0, r0, 0 } } }` | Direct-2を単一registerにbinding |

## WIDE.abi
<!-- ond-spec-id: conformance/numeric-wide/abi -->

要件は`OUT-01`とする。layoutは[Data Layout](../../targets/kagura-v1/machine.md#5-data-layout)に従う。\
`split` へ制御が移った時点の `r1..r5` は順に1、2、3、4、5とする。\
そのときの `[CFA]`、`[CFA+4]`、`[CFA+8]` は順に `0x55667788`、`0x11223344`、9となる。\
return直後の `r1..r4` は順に `0x55667788`、`0x11223344`、9、15である。\
`memory` はDirectの合計5 wordを返すため、entryの `r1` がreturn area、`r2..r3` が引数の低位・高位wordとなる。\
return後のareaに並ぶ5 wordは `0x55667788`、`0x11223344`、0、`0x3ff00000`、`0x00020000`。\
正常終了時、出力は1となり、`main.Layout`のaddress+4から8 byteを読むとlittle-endianの`0x3ff0000000000000`となる。

```ond
package main
type L struct { a:u8; b:f64; c:u8 }
var Layout: L
func split(a:u32,b:u32,c:u32,d:u32,e:u32,v:u64,last:u32) -> (u64,u32,u32) {
    return v,last,a+b+c+d+e
}
func memory(v:u64) -> (u64,f64,q16) { return v,1.0,2 }
func main() {
    var wide: u64 = 0x1122334455667788
    var value, last, sum = split(1,2,3,4,5,wide,9)
    var same, float, fixed = memory(value)
    Layout.b = float
    if same == wide && last == 9 && sum == 15 && float == 1 && fixed == 2 {
        unsafe { *(4294934608 as u32 as raw *u32) = 1 }
    }
}
```

## WIDE.memory
<!-- ond-spec-id: conformance/numeric-wide/memory -->

要件は`FAULT-01`とし、定義元は[Data Layout](../../targets/kagura-v1/machine.md#5-data-layout)と[対象fault](../../targets/kagura-v1/machine.md#faultと観測結果)とする。\
entry実行前に、linkで解決した`main.Values`のaddressから64 byteを`0xcc`で初期化し、offset 0・2・4のそれぞれのu8・u16・u8を11・1234・22で上書きする。\
この範囲への32 bit accessの列を、読取りoffset 0、4、書込みoffset 16、20の順と比較する。\
表のfaultは当該accessの応答としてbusが返す。\
値は4 byte little-endian単位で比較し、停止後に後続のaccessを行わない。

| fault注入 | 停止 | offset 16のword | offset 20のword |
| --- | --- | --- | --- |
| なし | 正常終了 | `0x04d2cc0b` | `0xcccccc16` |
| 2番目の読取り | BusFault | `0xcccccccc` | `0xcccccccc` |
| 2番目の書込み | BusFault | `0x04d2cc0b` | `0xcccccccc` |

```ond
package main
var Values: [8]u64
func main() {
    Values[2] = Values[0]
}
```

## WIDE.retention
<!-- ond-spec-id: conformance/numeric-wide/retention -->

要件は `FP-02` と `PTR-01`、定義元は[一時値の配置裁量](../../targets/kagura-v1/machine.md#34-非公開ローカル集約値)。\
通常のstack容量で実行し、出力のbinary32 bits `0x00000000` と正常終了を比較する。\
`1 + 2^-24` は偶数側の1へ丸められた後に1を引く。\
`save` が参照する変数への値の格納と呼出しを保持し、一時値のRAM内容とframe byte数は比較対象に含めない。

```ond
package main
func add(a:f32,b:f32) -> f32 { return a+b }
func save(p:*f32, v:f32) { *p = v }
func main() {
    var input:f32 = 1.0
    var middle = add(input,0x1p-24)
    var other = add(middle,-input)
    var result:f32 = 8.0
    save(&result,other)
    unsafe { *(4294934608 as raw *f32) = result }
}
```
