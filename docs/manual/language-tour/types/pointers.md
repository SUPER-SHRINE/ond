# ポインタ

`*T`は型`T`の値を指す参照型です。

## ポインタ型を使う

`*T`の形で型`T`の値を指します。

```ond title="main.ond"
package main

func main() {
    var value:    u32 = 7
    var pointer: *u32 = &value
    _ = pointer
}
```

### 指し先と寿命

同じ型の参照は`==`と`!=`で比較できます。\
`raw *T`を使うバスアドレスへのアクセスと`unsafe`の例は[rawポインタ](../unsafe/raw-pointers.md)を参照してください。

アドレスの取得は[参照](../memory/address.md)、参照先の読み書きは[参照外し](../memory/dereference.md)を参照してください。\
ポインタ型の規則は[型仕様](../../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。
