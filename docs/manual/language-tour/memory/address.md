# 参照

前置の`&`は、アドレスを取得できる値からmanaged referenceを作ります。

## アドレスを取得する

前置の`&`はアドレスを取得できる値からポインタを作ります。

```ond title="main.ond"
package main

func main() {
    var value:    u32 = 7
    var pointer: *u32 = &value
    _ = pointer
}
```

### アドレスを取得できる値

`&value`は変数、配列要素、構造体のフィールドなどの領域を指す参照を返します。\
`&Counter{value: 7}`は初期値を持つ新しい`Counter`を確保し、それを指す参照を返します。

```ond
type Counter struct { value: u32 }

func counter() -> *Counter {
    return &Counter{value: 7}
}
```

ポインタ型自体の説明は[ポインタ型を使う](../types/pointers.md#ポインタ型を使う)を参照してください。

address演算の条件は[式仕様](../../../../specs/ond/language/v1/expressions.md)を参照してください。
