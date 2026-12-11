# メモリ

`*T`は型`T`のstorageを指すmanaged referenceです。\
`&`はaddressableな値からmanaged referenceを作り、`*p`は参照先の型`T`の値へアクセスします。

addressと参照外しの型条件は[型仕様](../../../specs/ond/language/v1/types.md#nilとpointer)、addressable expressionの規則は[式仕様](../../../specs/ond/language/v1/expressions.md)を参照してください。

## pointer型

managed reference型は`*T`の形で、型`T`の値を指します。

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
`raw *T`を使うバスアドレスのアクセスと`unsafe`の例は[unsafeと低水準操作](unsafe.md)を参照してください。

pointer型の規則は[型仕様](../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。

## address-of `&`

前置の`&`はaddressableな値のaddressを取り、pointerを作ります。

```ond title="main.ond"
package main

func main() {
    var value:    u32 = 7
    var pointer: *u32 = &value
    _ = pointer
}
```

### addressableな値

`&value`は変数、配列要素、structのfieldなどのstorageを指す参照を返します。\
`&Counter{value: 7}`は初期値を持つ新しい`Counter`を確保し、それを指す参照を返します。

```ond
type Counter struct { value: u32 }

func counter() -> *Counter {
    return &Counter{value: 7}
}
```

pointer型自体の説明は[pointer型](memory.md#pointer型)を参照してください。

address演算の条件は[式仕様](../../../specs/ond/language/v1/expressions.md)を参照してください。

## dereference `*`

前置の`*`はpointerの指し先を読み書きします。

```ond title="main.ond"
package main

func main() {
    var value:    u32 = 7
    var pointer: *u32 = &value

    *pointer = 9
    _ = value
}
```

### 配列への参照とnil

`p: *[N]T`では、`p[i]`と`(*p)[i]`のどちらでも同じ要素を読み書きできます。\
`&p[i]`はその要素への参照を作ります。\
nilの参照外しや、実行時に判明する範囲外の添字はtrapで停止します。

Kaguraのアクセス幅と順序は[Data Layout](../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)を参照してください。

pointer accessの条件は[型仕様](../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。
