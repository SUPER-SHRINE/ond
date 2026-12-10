# dereference `*`

前置の`*`はpointerの指し先を読み書きします。

```ond title="main.ond"
package main

func main() {
    var value: u32 = 7
    var pointer: *u32 = &value
    *pointer = 9
    _ = value
}
```

## 指し先を読む

`*pointer`はpointerが指す`u32`値です。\
例では代入後に`value`が9になります。

## 配列への参照とnil

`p: *[N]T`では、`p[i]`と`(*p)[i]`のどちらでも同じ要素を読み書きできます。\
`&p[i]`はその要素への参照を作ります。\
nilの参照外しや、実行時に判明する範囲外の添字はtrapで停止します。

Kaguraのアクセス幅と順序は[Data Layout](../../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)を参照してください。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、pointer accessの条件は[型仕様](../../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。
