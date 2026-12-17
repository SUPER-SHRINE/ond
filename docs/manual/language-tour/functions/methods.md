# メソッド

メソッドを使うと、名前付き型に関連付けた関数を値やポインタから呼び出せます。

## メソッドを宣言して呼び出す

メソッドにはレシーバーと名前付き型を指定します。

```ond title="main.ond"
package main

type Counter struct {
    value: u32
}

func (counter: *Counter) Increment() {
    counter.value++
}

func (counter: Counter) Value() -> u32 {
    return counter.value
}

func main() {
    var counter: Counter = Counter{value: 4}
    counter.Increment()
    _ = counter.Value()
}
```

### レシーバーを書く

`func (counter: *Counter) Increment()`はポインタレシーバーです。\
メソッド内で元の値のfieldを更新できます。

### メソッドを呼び出す

値レシーバーの`Value`は値を読み取り、`u32`を返します。

### インターフェース経由で呼び出す

インターフェースの構成、変換と呼び出しは[インターフェース](../types/interfaces.md)の例を参照してください。

レシーバーの条件は[型仕様](../../../../specs/ond/language/v1/types.md#method)を参照してください。
