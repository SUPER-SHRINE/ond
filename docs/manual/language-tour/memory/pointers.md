# pointer型

managed reference型は`*T`の形で、型`T`の値を指します。

```ond title="main.ond"
package main

func main() {
    var value: u32 = 7
    var pointer: *u32 = &value
    _ = pointer
}
```

## pointer型を書く

`*u32`は`u32`のstorageを指すmanaged reference型です。\
pointerは値として変数に保持できます。

## 指し先と寿命

例ではpointerがlocal変数`value`を指します。\
同じ型の参照は`==`と`!=`で比較できます。\
デバイスのバスアドレスを扱う場合は`raw *T`を使い、参照外しやアドレス変換を`unsafe`内で行います。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、pointer型の規則は[型仕様](../../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。
