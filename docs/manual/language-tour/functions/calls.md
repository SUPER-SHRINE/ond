# 関数呼び出し

関数名の後ろに括弧でargumentを並べて呼び出します。

```ond title="main.ond"
package main

func multiply(value: u32, factor: u32) -> u32 {
    return value * factor
}

func main() {
    var result: u32 = multiply(6, 7)
    _ = result
}
```

## argumentを渡す

`multiply(6, 7)`は左から順にargumentを渡します。\
\
固定のparameterごとに、対応する型のargumentを一つ渡します。

## 結果を受け取る

この関数は`u32`を一つ返すため、call結果を`result`へ格納できます。\
\
戻り値のない関数も呼び出せます。

## 可変長parameter

parameter列の末尾に`values: ...u32`と書くと、`u32`の値を任意の個数で受け取れます。\
関数内で`values`を使うときの型は`[]u32`です。

```ond
package main

func count(base: u32, values: ...u32) -> u32 {
    return base + len(values)
}

func main() {
    var inputs = []u32{10, 20, 30}
    var call: func(u32, ...u32) -> u32 = count

    _ = call(5)           // 5
    _ = call(5, 10, 20)   // 7
    _ = call(5, inputs...) // 8
}
```

`inputs...`を使う呼出しでは、関数内での要素の変更が元のsliceからも見えます。\
要素を個別に並べた呼出しでは、それらの値を格納する新しいsliceが作られます。\
`func(u32, ...u32) -> u32`と`func(u32, []u32) -> u32`は異なる関数型です。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、callとsignatureは[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。
