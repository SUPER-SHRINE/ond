# 値

## 整数値

整数リテラルは10進、2進、8進、16進で記述できます。\
型の文脈がない場合の既定型は`i32`です。

```ond title="main.ond"
package main

func main() {
    var decimal:     u32 = 42
    var hexadecimal: u32 = 0x2a
    var binary:      u32 = 0b101010
    var large:       u64 = 4294967296
    var negative:    i64 = -4294967296

    _ = decimal + hexadecimal + binary
    _ = large
    _ = negative
}
```

### 型と値の範囲

32ビットで表せない整数には、符号の有無に応じて`u64`や`i64`を選びます。\
初期値は指定した型で表せる範囲に収めてください。

各整数型の範囲は[型の一覧](../../../specs/ond/language/v1/types.md#型)で確認できます。\
リテラルの綴りは[字句仕様](../../../specs/ond/language/v1/lexical.md#source形式)、値と型は[型仕様](../../../specs/ond/language/v1/types.md#型同一性)を参照してください。

## 小数の値

型文脈がない浮動小数点リテラルの型は`f32`です。\
`f64`や固定小数点の`q16`、`q32`を宣言型に使うと、その型で値を受け取れます。

```ond title="main.ond"
package main

func main() {
    var ratio:   f32 = 1.5
    var scaled:  f32 = ratio * 2.0
    var precise: f64 = 1.5
    var offset:  q32 = 1.5

    _ = scaled
    _ = precise * 2.0
    _ = offset * 2.0
}
```

### 小数表記

`1.5`のように小数点を含めて値を書けます。

### 小数を保持する型を選ぶ

`f64`は倍精度浮動小数点型で、`q16`と`q32`は小数部がそれぞれ16ビット、32ビットの固定小数点型です。\
型ごとの表現や演算時の丸めは[浮動小数点演算](../../../specs/ond/language/v1/runtime-behavior.md#floating-point-arithmetic)と[固定小数点演算](../../../specs/ond/language/v1/runtime-behavior.md#fixed-point-arithmetic)を参照してください。

### 指数表記

`1e-2`のように指数を指定できます。\
リテラルの構文は[字句仕様](../../../specs/ond/language/v1/lexical.md#source形式)、型の決まり方は[型仕様](../../../specs/ond/language/v1/types.md#型同一性)を参照してください。

## 真偽値

真偽値リテラルは`true`と`false`で、型は`bool`です。

```ond title="main.ond"
package main

func main() {
    var ready:    bool = true
    var finished: bool = false
    var canStart: bool = ready && !finished

    _ = canStart
}
```

### 真と偽を書く

`true`と`false`をそのまま値として使えます。

### 真偽値

真偽値リテラルは`true`と`false`で、型は`bool`です。を組み合わせる

論理演算の短絡規則は式仕様に従います。

型と演算は[型仕様](../../../specs/ond/language/v1/types.md#型同一性)と[式仕様](../../../specs/ond/language/v1/expressions.md#式と評価順)に定義されています。

## 文字列リテラル

文字列リテラルの型は`string`です。\
文字列が保持するbyte列は変更不可で、長さや添字はbyte単位です。\
`s[lo:hi]`では両端の添字を指定し、元の文字列とstorageを共有する部分を得ます。

```ond
const Greeting = "hi" + "!"

var text  = Greeting[0:2]
var first = text[0]
var same  = text == "hi"
```

quoted literalは二重引用符で囲みます。

raw literalはバッククォートで囲み、その中のバックスラッシュも入力したとおりのbyteになります。
`"a\x00\xff"`には`a`、NUL、`0xff`の3 byteが含まれます。

escapeは[字句仕様](../../../specs/ond/language/v1/lexical.md#source形式)、文字列の操作は[文字列型](../../../specs/ond/language/v1/types.md#文字列型)を参照してください。

## nil値

`nil`はmanaged pointer、関数pointer、interface型のnil値で、型を決める文脈が必要です。

```ond title="main.ond"
package main

func main() {
    var address: *u32 = nil
    var empty:   *u32 = nil

    _ = address == empty
}
```

### 型を指定する

型文脈のない`nil`は値として使えません。

### nilを比較する

nilの型条件は[型仕様](../../../specs/ond/language/v1/types.md#nilとpointer)に定義されています。

同じ型のpointer値は`==`や`!=`で比較でき、interface値は`nil`と比較できます。\
nil pointerを参照外しする前に、nilでないことを確認してください。
