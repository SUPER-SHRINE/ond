# 文字列、ラムダ、deferの適合case
<!-- ond-spec-id: conformance/cases/string-lambda-defer -->

Ond Language v1、target `kagura-v1`、ABI `ond-kagura-v4`を適用する。各caseは独立projectとし、示した全文を`main.ond`に置く。実行caseはCore受理後にbuild・link・実行し、manifest、初期状態、出力、停止の比較は[Kagura共通実行契約](./kagura-integers.md)に従う。Core拒否caseは[入力と期待結果の共通契約](./README.md#入力と期待結果の読み方)に従う。

## 文字列の演算と変換
<!-- ond-spec-id: conformance/string-lambda-defer/strings -->

`STR-01.bytes`と`STR-02.operations`は同じ入力と実行を使う。定義元は[文字列リテラル](../../language/v1/expressions.md#文字列リテラル)と[文字列型](../../language/v1/types.md#文字列型)である。OUTPUTの先頭11 wordが`[5, 233, 255, 0, 2, 42, 255, 0, 3, 1, 1]`、続くwordがSENTINEL、終了通知が0となることを比較する。

```ond
package main
const Literal = "音\xff" + "\000"
const Size = len(Literal)
const First = Literal[0]
var Global: string = "left" + "right"
func sub(s: string, lo: u32, hi: u32) -> string { return s[lo:hi] }
func join(a: string, b: string) -> string { return a + b }
func main() {
    var view = sub(Literal, 3, 5)
    var a = view as []u8
    var b = view as []u8
    var copy = a as string
    a[0] = 42
    var empty: string
    var tail = sub(Global, 4, 7)
    var result = join(tail, view)
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = Size
        out[1] = First as u32
        out[2] = view[0] as u32
        out[3] = view[1] as u32
        out[4] = len(view)
        out[5] = a[0] as u32
        out[6] = b[0] as u32
        out[7] = len(empty)
        out[8] = len(tail)
        if empty == "" && copy != (a as string) { out[9] = 1 }
        if result == "rig\xff\000" && copy == view { out[10] = 1 }
    }
}
```

`STR-02.bounds-index`、`STR-02.bounds-range`は次の全文の`READ`を表に従い置換する。OUTPUTの先頭wordが1、次のwordと終了通知がSENTINELのまま、INVALID_INSTRUCTIONで停止することを比較する。

```ond
package main
func main() {
    var s = "ab"
    var n: u32 = 3
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = 1
        READ
        out[1] = 2
    }
}
```

| Case ID | `READ` | 不成立条件 |
| --- | --- | --- |
| STR-02.bounds-index | `_ = s[n]` | index < length |
| STR-02.bounds-range | `_ = s[0:n]` | hi <= length |

## ラムダのcaptureと関数値
<!-- ond-spec-id: conformance/string-lambda-defer/function-values -->

`FUNC-01.snapshots`の定義元は[関数リテラル](../../language/v1/expressions.md#関数リテラル)と[関数型](../../language/v1/types.md#関数型)である。OUTPUTの先頭6 wordが`[12, 27, 35, 3, 1, 11]`、続くwordがSENTINEL、終了通知が0となることを比較する。`choose`から返る二つの関数値はそれぞれの評価時に`x`をcopyし、`shared`から返る関数値はmanaged referenceを介して元の状態を更新する。

```ond
package main
func choose() -> (func(u32) -> u32, func(u32) -> u32) {
    var x: u32 = 10
    var first = func(n: u32) -> u32 { return x + n }
    x = 20
    var second = func(n: u32) -> u32 { n += 1; return x + n }
    x = 30
    return first, second
}
func shared() -> func(u32) -> u32 {
    var x: u32 = 30
    var p = &x
    return func(n: u32) -> u32 { *p += n; return *p }
}
func addOne(n: u32) -> u32 { return n + 1 }
func main() {
    var first, second = choose()
    var step = shared()
    var missing: func(u32) -> u32
    var named: func(u32) -> u32 = addOne
    var a = first(2)
    var b = second(6)
    var c = step(5)
    var d = func(n: u32) -> u32 { return n + 1 }(1)
    var e = (func(n: u32) -> u32 { return n + 1 })(d)
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = a
        out[1] = b
        out[2] = c
        out[3] = e
        if missing == nil && nil != first { out[4] = 1 }
        out[5] = named(10)
    }
}
```

`NIL-02.argument-effects`は[関数呼出し](../../language/v1/runtime-behavior.md#関数呼出し)のnil検査順を確認する。OUTPUTの先頭wordが12、第2 wordと終了通知がSENTINELのまま、INVALID_INSTRUCTIONで停止することを比較する。

```ond
package main
func mark(n: u32) -> u32 {
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = out[0] * 10 + n
    }
    return n
}
func main() {
    unsafe { *(536871168 as raw *u32) = 0 }
    var callback: func(u32, u32)
    callback(mark(1), mark(2))
    unsafe { *(536871172 as raw *u32) = 3 }
}
```

## Deferの登録と正常終了
<!-- ond-spec-id: conformance/string-lambda-defer/defer -->

`DEFER-01.order`は[defer](../../language/v1/statements.md#defer)の評価、登録、実行順を確認する。OUTPUT先頭2 wordは`[6, 123685472]`、次のwordがSENTINEL、終了通知は0となる。`choose`と`argument`が登録時の桁を追加し、`return`が6を追加して戻り値を確定した後に、各登録が逆順で実行される。methodは登録時のreceiver値で呼ばれる。

```ond
package main
var Trace: u32
type Receiver struct { tag: u32 }
func mark(n: u32) -> u32 { Trace = Trace * 10 + n; return n }
func choose() -> func(u32) -> u32 { mark(1); return mark }
func argument(n: u32) -> u32 { return mark(n) }
func (r: Receiver) record(n: u32) { mark(r.tag + n) }
func run() -> u32 {
    defer choose()(argument(2))
    var receiver = Receiver{tag: 4}
    defer receiver.record(argument(3))
    receiver.tag = 9
    var i: u32 = 4
    for i <= 5 {
        defer mark(i)
        i++
    }
    defer func() { mark(8) }()
    return mark(6)
}
func main() {
    var value = run()
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = value
        out[1] = Trace
    }
}
```

`DEFER-01.fault`は次の全文を使う。OUTPUT先頭wordが2で第2 wordと終了通知がSENTINELのまま、INVALID_INSTRUCTIONで停止することを比較する。登録済みのnil関数呼出しが正常終了処理を中断する。

```ond
package main
func write(n: u32) {
    unsafe { *(536871168 as raw *u32) = n }
}
func main() {
    var missing: func()
    defer write(3)
    defer missing()
    write(2)
}
```

## 名前付き戻り値
<!-- ond-spec-id: conformance/string-lambda-defer/named-results -->

`CALL-04.results`は[名前付き戻り値](../../language/v1/declarations.md#名前付き戻り値)と[返却順序](../../language/v1/statements.md#return)を確認する。\
OUTPUT先頭7 wordは`[1234, 1, 0, 12, 5, 6, 6]`、次のwordはSENTINEL、終了通知は0となる。\
`work`では無名位置の評価で`value`が1、12と変化し、逆順で登録を実行すると123、1234に変わる。\
無名位置には評価済みの1と12を返し、`zero`にはzero valueを返す。\
関数値とinterfaceを通じた呼出しには宣言順と型が同じsignatureを使い、`direct`は登録のない呼出しでも無名位置の評価後に名前付きの値を読むことを確認する。

```ond
package main
type T struct { n: u32 }
type Reader interface { Read() -> (described: u32) }
func (t: T) Read() -> (value: u32) { value = t.n; return (value) }
func alter(p: *u32, digit: u32) -> u32 { *p = *p * 10 + digit; return *p }
func work() -> (value: u32, u32, zero: u32, u32) {
    var p = &value
    defer alter(p, 4)
    defer func() { alter(p, 3) }()
    value, initial := 0 as u32, 1 as u32
    return value, alter(p, initial), zero, alter(p, 2)
}
func direct() -> (value: u32, u32) {
    return value, alter(&value, 6)
}
func main() {
    var callback: func() -> (u32, before: u32, u32, after: u32) = work
    var value, first, zero, second = callback()
    var reader = T{n: 5} as Reader
    var literal = func() -> (n: u32) { n = reader.Read(); return n }
    var directNamed, directUnnamed = direct()
    unsafe {
        var out = 536871168 as raw *u32
        out[0] = value
        out[1] = first
        out[2] = zero
        out[3] = second
        out[4] = literal()
        out[5] = directNamed
        out[6] = directUnnamed
    }
}
```

## 不成立入力
<!-- ond-spec-id: conformance/string-lambda-defer/rejections -->

次の全文の`INVALID`を各行の文に置換する。置換した文の対応するsource位置で表の成立条件違反を診断することを比較する。

```ond
package main
func main() {
    var s = "ab"
    var x: u32 = 1
    var f: func()
    INVALID
}
```

| Case ID | `INVALID` | Phase | 不成立条件 |
| --- | --- | --- | --- |
| STR-02.write | `s[0] = 42` | Core | 文字列要素は代入先にならない |
| STR-02.address | `_ = &s[0]` | Core | 文字列要素はaddressableでない |
| STR-02.array | `var bytes: [2]u8 = "ab"` | Core | 初期値と要求型が一致しない |
| STR-02.implicit | `var bytes: []u8 = s` | Core | 初期値と要求型が一致しない |
| STR-02.bounds-static | `_ = "ab"[2]` | Core | indexが既知の長さの範囲外 |
| STR-02.open-range | `_ = s[:1]` | Parse | 両境界を指定する |
| FUNC-01.reassign | `_ = func() { x = 2 }` | Core | captureしたbindingへの代入 |
| FUNC-01.address | `_ = func() -> *u32 { return &x }` | Core | captureしたbindingのaddress取得 |
| FUNC-01.compare | `_ = f == f` | Core | 比較相手にnil literalを要求 |
| FUNC-01.unsafe | `unsafe { _ = func() { _ = 536871168 as raw *u32 } }` | Core | raw pointer変換に本体内のunsafeを要求 |
| FUNC-01.asm | `unsafe { asm (r1 <- f) {} }` | Core | 関数型は[asm bindingの許容型](../../language/v1/inline-assembly.md#bindingと型)に含まれない |
| DEFER-01.block | `defer { f() }` | Parse | operandをcall式で記述する |
