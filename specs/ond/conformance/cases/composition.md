# Structの埋め込みとInterfaceの適合case
<!-- ond-spec-id: conformance/cases/composition -->

適用版はOnd Language v1、target `kagura-v1`、ABI `ond-kagura-v4`、Contract revision 14である。\
要件`COMP-01`の定義元は[structの埋め込み](../../language/v1/types.md#structの埋め込み)と[member選択](../../language/v1/types.md#member選択)、`COMP-02`の定義元は[interface](../../language/v1/types.md#interface)と[interfaceへの変換](../../language/v1/types.md#interfaceへの変換)とする。\
要件`CALL-05`の定義元は[method値](../../language/v1/types.md#method値)とする。\
各caseは独立projectとし、manifest、Core、診断の比較には[共通case契約](./README.md#入力と期待結果の読み方)を使う。\
Kagura実行の配置、初期状態、出力、終了通知は[Kagura共通実行契約](./kagura-integers.md)に従う。

## 埋め込み、snapshot、共有とnarrowing
<!-- ond-spec-id: conformance/composition/dispatch -->

`COMP-01.selection`と`COMP-02.dispatch`は次の2 fileをcompileし、Kaguraで実行する。\
`OUTPUT`の先頭9 wordが`[33, 17, 11, 17, 17, 1, 29, 4, 17]`、次のwordがSENTINEL、終了通知が0となることを照合する。\
最初の2 wordは直接fieldの優先と明示経路、続く4 wordは値copy、元の変数への書込み、合成で直接指定していないsubsetとnil参照の変換結果である。\
最後の3 wordはDirect-3とDirect-1の戻り値、registerに収まらないinterface引数の全体配置を経由した結果を示す。

`main.ond`

```ond
package main
import "test/lib"

type B struct { lib.A; Value: u32 }
type Read interface { Read() -> u32 }
type Edit interface { Add(n: u32) }
type Both interface { Read; Edit; Read() -> u32 }
type OtherRead interface { Read() -> u32 }

func direct(v: OtherRead) -> (OtherRead, u32) {
    return v, 4
}

func stack(a: u64, b: u64, v: OtherRead, tail: u32) -> u32 {
    return v.Read() + tail
}

func main() {
    var b = B{A: lib.A{Value: 10}, Value: 33}
    b.Add(1)
    var snapshot = b as Read
    var shared = (&b) as Both
    shared.Add(6)
    var narrow = shared as OtherRead
    var empty: *B = nil
    var none = empty as Both
    var through, extra = direct(narrow)
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = b.Value
        output[1] = b.A.Value
        output[2] = snapshot.Read()
        output[3] = shared.Read()
        output[4] = narrow.Read()
        output[5] = 0
        if none == nil { output[5] = 1 }
        output[6] = stack(1, 2, through, 12)
        output[7] = extra
        output[8] = through.Read()
    }
}
```

`lib/values.ond`

```ond
package lib
type A struct { Value: u32 }
func (a: A) Read() -> u32 { return a.Value }
func (a: *A) Add(n: u32) { a.Value += n }
```

## 静的な成立条件
<!-- ond-spec-id: conformance/composition/static -->

各行を独立に適用する。\
`main.ond`を次の共通sourceとし、`DECL`と`BODY`を表の断片に置換してCoreで検査する。\
compile error行は置換した宣言または式に対応する原因位置での拒否を比較し、`COMP-01.pointer-field`は構文解析による拒否を比較する。\
受理行は診断なしの成功を比較する。

```ond
package main
type A struct { X: u32 }
type B struct { A }
type C struct { A }
type D struct { B; C }
type R interface { Read() -> u32 }
type W interface { Write(x: u32) }
type RW interface { R; W }
func (a: A) Read() -> u32 { return a.X }
func (a: *A) Write(x: u32) { a.X = x }
func consume(a: A) {}
DECL
func main() {
    var b: B
    var d: D
    BODY
}
```

| Case ID | DECL | BODY | 期待 |
| --- | --- | --- | --- |
| COMP-01.ambiguous-field | 空 | `_ = d.X` | 同じ最小深度にfieldへの経路が2本ありcompile error |
| COMP-01.ambiguous-method | 空 | `_ = d.Read()` | 同じ最小深度にmethodへの経路が2本ありcompile error |
| COMP-01.path | 空 | `d.B.A.X = 2; _ = d.C.Read()` | 明示経路を選択でき受理 |
| COMP-01.pointer-field | `type Bad struct { *A }` | 空 | 埋め込み位置が型名の構文を満たさずcompile error |
| COMP-01.interface-field | `type Bad struct { R }` | 空 | 埋め込みfieldのunderlying型がstruct条件を満たさずcompile error |
| COMP-01.named-fields | `type Good struct { Ptr: *A; Test: R }` | 空 | 名前付きfieldとして受理 |
| COMP-02.anonymous-host | 空 | `var host: struct { A }; _ = host as R; _ = (&host) as W` | 無名struct型からも埋め込み経路のmethodを選択でき受理 |
| COMP-01.no-coercion | 空 | `consume(b)` | 引数に指定型`A`の値を要求しcompile error |
| COMP-02.explicit | 空 | `var r: R = b` | 初期値に指定型`R`の値を要求しcompile error |
| COMP-02.receiver | 空 | `_ = b as W` | 値の集合にpointer receiverの`Write`がなくcompile error |
| COMP-02.ambiguous | 空 | `_ = d as R` | `Read`の最小深度の経路を一意に選択できずcompile error |
| COMP-02.narrow-only | 空 | `var r = b as R; _ = r as RW` | `R`の集合に`Write`がなくcompile error |
| COMP-02.conflict | `type Bad interface { R; Read() -> i32 }` | 空 | 同じmethod keyのsignatureが衝突しcompile error |
| COMP-02.empty | `type Bad interface {}` | 空 | method集合が空でcompile error |
| COMP-02.recursive | `type Bad interface { Bad; Read() -> u32 }` | 空 | 構成経路が循環しcompile error |
| COMP-02.equality | 空 | `var r = b as R; _ = r == r` | interface式に許された比較形式を満たさずcompile error |
| COMP-02.signature | `type Bad interface { Read() -> i32 }` | `_ = b as Bad` | 同名のmethodの戻り値型が異なりcompile error |

## Package境界のmember可視性
<!-- ond-spec-id: conformance/composition/visibility -->

`lib/values.ond`を次のsourceとする。\
各行は`main.ond`の`BODY`を置換し、Kagura実行またはCoreで比較する。

```ond
package lib
type inner struct { Public: u32; hidden: u32 }
type Outer struct { inner }
type Seal interface { Check() -> u32 }
func (v: inner) Check() -> u32 { return v.check() }
func (v: inner) check() -> u32 { return v.hidden }
func New() -> Outer { return Outer{inner: inner{Public: 3, hidden: 8}} }
func ReadSeal(s: Seal) -> u32 { return s.Check() }
```

```ond
package main
import "test/lib"
func main() {
    var v = lib.New()
    BODY
}
```

| Case ID | BODY | 期待 |
| --- | --- | --- |
| COMP-01.private-path | `_ = v.inner.Public` | 明示した`inner`が非公開でCoreで拒否 |
| COMP-01.private-field | `_ = v.hidden` | 末端`hidden`が非公開でCoreで拒否 |
| COMP-02.private-method | `_ = v.check()` | 末端`check`が非公開でCoreで拒否 |
| COMP-02.cross-package | `var sealed = v as lib.Seal; unsafe { var output = 536871168 as raw *u32; output[0] = v.Public; output[1] = lib.ReadSeal(sealed) }` | OUTPUTの先頭2 wordが`[3, 8]`、次のwordがSENTINEL、終了通知が0 |

`COMP-02.cross-package`では、公開末端`Public`と`Seal`の公開要件`Check`を選択する。\
`Check`の本体は同じpackage内の非公開method`check`に処理を委ねる。

`COMP-02.private-requirement`では、`package main`の`main.ond`に`type Iface interface { hidden() }`と`func main() {}`を置く。\
Coreは小文字で始まる要件名`hidden`の位置を主位置とするcompile errorを返す。

## Interfaceが保持するstorage
<!-- ond-spec-id: conformance/composition/storage -->

`COMP-02.storage`は次のsourceをbuildし、Kaguraで実行する。\
OUTPUTの先頭4 wordが`[31, 31, 54, 12]`、次のwordがSENTINEL、終了通知が0となることを照合する。\
前半2 wordはsnapshotに格納したmanaged referenceと元の変数の参照、3番目はinterior referenceから変換したinterfaceのreceiver、最後のwordは`allocating`で生成した値を示す。\
interfaceは呼出しをまたいで値を保持し、baseが指すblockおよび型記述子から辿れるstorageを生存させる。

```ond
package main
type R interface { Read() -> u32 }
type A struct { ptr: *u32 }
type B struct { pad: u32; item: A }
func (a: A) Read() -> u32 { return *a.ptr }

func boxed() -> R {
    var value: u32 = 31
    var a = A{ptr: &value}
    return a as R
}

func interior() -> R {
    var value: u32 = 54
    var b = B{pad: 9, item: A{ptr: &value}}
    return (&b.item) as R
}

func allocating(n: u32) -> u32 {
    var values = make([]u32, n)
    values[1] = 12
    return values[1]
}

func main() {
    var snapshot = boxed()
    var shared = interior()
    var first = snapshot.Read()
    var extra = allocating(3)
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = first
        output[1] = snapshot.Read()
        output[2] = shared.Read()
        output[3] = extra
    }
}
```

## Nil interfaceの停止と引数の評価
<!-- ond-spec-id: conformance/composition/nil-dispatch -->

`COMP-02.nil-dispatch`は次のsourceをKaguraで実行する。\
`OUTPUT`の先頭wordを`12`、第2 wordと終了通知をSENTINELと比較し、sourceの`current.Read(mark(1), mark(2))`に対応する`INVALID_INSTRUCTION`での停止を確認する。\
debug metadataは元のcall式のsource span、`ExplicitTrap`、message `nil interface method call`と照合する。\
2個の引数は左から右に一度ずつ評価される。呼出しにはそれ以前に評価されたnil receiverを使うため、`mark`内で`current`を書き換えた後もtrapで停止する。

```ond
package main
type R interface { Read(a: u32, b: u32) -> u32 }
type Item struct { Value: u32 }
func (item: Item) Read(a: u32, b: u32) -> u32 { return item.Value + a + b }
var current: R
var calls: u32
func mark(n: u32) -> u32 {
    calls = calls * 10 + n
    current = (Item{Value: 5}) as R
    unsafe {
        var output = 536871168 as raw *u32
        output[0] = calls
    }
    return n
}
func main() {
    _ = current.Read(mark(1), mark(2))
    unsafe {
        var output = 536871168 as raw *u32
        output[1] = 9
    }
}
```


## Method値のreceiverとsignature
<!-- ond-spec-id: conformance/composition/method-value-capture -->

`CALL-05.capture`は次の`main.ond`をcompileし、Kaguraで実行する。\
`OUTPUT`の先頭13 wordは順に`[1, 3, 3, 7, 7, 7, 9, 11, 2, 10, 7, 0, 1]`、次のwordはSENTINEL、終了通知は0となる。\
関数を2回呼んでもreceiverは生成時の1回だけ評価される。value receiverのcopy、埋め込みfieldの選択、pointer receiverへの書込み、interfaceのcopy、可変長引数のslice共有と省略、nil concrete pointerと直接fieldの優先を照合する。

```ond
package main
type A struct { Value:u32 }
func (a:A) Read() -> u32 { return a.Value }
func (a:*A) Set(value:u32) { a.Value = value }
func (a:*A) IsNil() -> bool { return a == nil }
func (a:A) Sum(values:...u32) -> (u32,u32) {
    var old:u32
    if len(values) != 0 { old = values[0]; values[0] = 10 }
    return a.Value + old, len(values)
}
type Outer struct { A }
type Shield struct { A; Read:func() -> u32 }
type Reader interface { Read() -> u32; Sum(...u32) -> (u32,u32) }
var evaluations:u32
func create() -> A { evaluations += 1; return A{Value:3} }
func escape() -> func() -> u32 { return create().Read }
func main() {
    var once = escape()
    var outer = Outer{A:A{Value:7}}
    var promoteFromPointer = (&outer).Read
    var set = (&outer.A).Set
    var pointer = &outer.A
    var copy = (*pointer).Read
    var viaInterface:Reader = outer as Reader
    var read:func() -> u32 = viaInterface.Read
    var sum:func(...u32) -> (u32,u32) = viaInterface.Sum
    set(9)
    viaInterface = outer as Reader
    var nilPointer:*A
    var nilCheck = nilPointer.IsNil
    var field = Shield{Read:func() -> u32 { return 1 }}.Read
    var spread = []u32{4,5}
    var total, count = sum(spread...)
    var emptyTotal, emptyCount = sum()
    unsafe {
        var output = 536871168 as raw *u32
        output[1] = once()
        output[2] = once()
        output[3] = promoteFromPointer()
        output[4] = copy()
        output[5] = read()
        output[6] = viaInterface.Read()
        output[7] = total
        output[8] = count
        output[9] = spread[0]
        output[10] = emptyTotal
        output[11] = emptyCount
        output[12] = 0
        if nilCheck() { output[12] = field() }
        output[0] = evaluations
    }
}
```

## Nil interfaceのmethod値
<!-- ond-spec-id: conformance/composition/method-value-nil-interface -->

`CALL-05.nil-interface`は次の`main.ond`をcompileし、Kaguraで実行する。\
`OUTPUT`の先頭2 wordが`[1, 42]`、次のwordがSENTINELとなる時点で`InvalidInstruction` faultで停止し、終了通知はSENTINELを保持する。\
1はnil receiverから非nilの関数値が生成されたこと、42は呼出しの引数評価がtrapより先に完了したことを示す。

```ond
package main
type Value struct {}
type Reader interface { Read(u32) }
func (value:Value) Read(_:u32) {}
var Current:Reader
func effect() -> u32 {
    unsafe { *(536871172 as raw *u32) = 42 }
    return 1
}
func main() {
    var f = Current.Read
    if f == nil { return }
    unsafe { *(536871168 as raw *u32) = 1 }
    Current = Value{} as Reader
    f(effect())
}
```

## Method値の静的成立条件
<!-- ond-spec-id: conformance/composition/method-value-static -->

[静的な成立条件の共通source](#静的な成立条件)の`DECL`を空とし、各行の`BODY`を独立に置換する。\
Coreの診断位置は不成立のselector式またはそのbaseに対応する。

| Case ID | BODY | 期待 |
| --- | --- | --- |
| `CALL-05.exact-value` | `var a:A; _ = a.Read` | 受理 |
| `CALL-05.exact-pointer` | `var a:A; _ = (&a).Write` | 受理 |
| `CALL-05.explicit-deref` | `var a:*A; _ = (*a).Read` | 受理 |
| `CALL-05.promoted-value` | `_ = (&b).Read` | 受理 |
| `CALL-05.implicit-address` | `var a:A; _ = a.Write` | compile error |
| `CALL-05.implicit-deref` | `var a:*A; _ = a.Read` | compile error |
| `CALL-05.promoted-pointer` | `_ = (&b).Write` | compile error |
| `CALL-05.ambiguous` | `_ = d.Read` | compile error |
| `CALL-05.unbound` | `_ = A.Read` | compile error |
