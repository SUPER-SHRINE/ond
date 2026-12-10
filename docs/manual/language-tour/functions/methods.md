# メソッド

メソッドはreceiverを持つ関数です。\
\
名前付き型に対して宣言します。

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

## receiverを書く

`func (counter: *Counter) Increment()`はpointer receiverです。\
\
method内で元の値のfieldを更新できます。

## methodを呼ぶ

`counter.Increment()`のように値の後ろにmethod名を書きます。\
\
value receiverの`Value`は値を読み取り、`u32`を返します。

## interface経由で呼ぶ

`interface` には呼び出しに必要なmethodを記述します。\
以下の例を先ほどの `main` と入れ替えると、値の変換と参照の変換を試せます。

```ond
type Reader interface { Value() -> u32 }
type MutableReader interface { Reader; Increment() }

func main() {
    var counter = Counter{value: 4}
    var snapshot = counter as Reader
    var shared = (&counter) as MutableReader
    shared.Increment()
    var reader = shared as Reader
    _ = snapshot.Value() // 4
    _ = reader.Value()   // 5
}
```

`counter as Reader` は変換時の値をcopyし、`(&counter) as MutableReader` は元の変数を共有します。\
methodの適合と変換の条件は[interfaceの型仕様](../../../../specs/ond/language/v1/types.md#interface)を参照してください。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、receiver条件は[型仕様](../../../../specs/ond/language/v1/types.md#method)を参照してください。
