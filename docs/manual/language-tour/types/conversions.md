# 型変換

`as`で式の値を指定した型へ明示的に変換します。

## 値を別の型へ変換する

次の例では、`u32`の値をより狭い整数型`u8`へ変換しています。

```ond title="main.ond"
package main

func main() {
    var wide:   u32 = 42
    var narrow: u8  = wide as u8
    _ = narrow
}
```

変換できる型の組み合わせと定数値の範囲条件は型ごとに定められています。\
数値の定義型どうしは、基底型の変換規則を満たす場合に`as`で変換できます。\
同じ基底型を持つ定義型は、宣言したパッケージが異なる場合も`as`で相互に変換できます。

## 無名型を変換先に指定する

`as`の後ろには型名だけでなく、構造体のような無名型も直接書けます。

```ond title="main.ond"
package main

type Point struct { x: i32; y: i32 }

func main() {
    p := Point{x: 3, y: 4}
    q := p as struct { x: i32; y: i32 }
    _ = q.x
}
```

この例では、両方の構造体でフィールドの数・順序・名前・型と埋め込みの有無が一致し、非公開フィールドも同じパッケージに属しています。\
そのため、`q.x`は`p.x`と同じ`3`です。\
[インターフェース](interfaces.md)への変換では、必要なメソッドが揃っているかを調べます。

## 数値リテラルを変換する

`0.1 as f64`は、小数リテラルを`f64`の精度で直接受け取ります。\
先に`f32`変数へ入れてから`as f64`で変換すると、`f32`で丸めた値が変換元になります。

変換先の型、定義型どうしの変換、定数値の範囲条件は[型仕様](../../../../specs/ond/language/v1/types.md#型同一性)を参照してください。

## 固定小数点の格納ビットを再解釈する

`as bits`を使うと、固定小数点数のビット列を同じ幅の整数として扱えます。\
例えば`-0.25`を格納した`q16`から、そのビット列を`u32`で取り出せます。

```ond title="main.ond"
package main

func main() {
    var phase: q16 = -0.25
    var encoded: u32 = phase as bits u32 // 0xffffc000
    var restored: q16 = encoded as bits q16 // -0.25
    _ = restored
}
```

利用できる型の組み合わせは[格納bitsの再解釈](../../../../specs/ond/language/v1/types.md#格納bitsの再解釈)を参照してください。
