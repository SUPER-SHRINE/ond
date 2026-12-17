# 参照外し

前置の`*`で参照型の指し先を読み書きします。

## 参照先を読む・更新する

前置の`*`は参照先を読み書きします。

```ond title="main.ond"
package main

func main() {
    var value:    u32 = 7
    var pointer: *u32 = &value

    *pointer = 9
    _ = value
}
```

`pointer`は変数`value`を指しているので、`*pointer = 9`を実行すると`value`は`9`になります。

### 配列を指すポインタとnil

`p: *[N]T`では、`p[i]`と`(*p)[i]`のどちらでも同じ要素を読み書きできます。\
`&p[i]`はその要素への参照を作ります。\
nilを参照外ししたり、実行時に範囲外の添字を使ったりすると、プログラムは停止します。

Kaguraのアクセス幅と順序は[データ配置](../../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)を参照してください。

ポインタアクセスの条件は[型仕様](../../../../specs/ond/language/v1/types.md#nilとpointer)を参照してください。
