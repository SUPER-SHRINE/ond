# 関数リテラル

関数リテラルは式の中で関数値を作ります。\
関数型は[関数型と関数値](function-types.md)で説明します。

## 関数リテラルで値を作る

`func(x: u32) -> u32 { ... }`のような関数リテラルで、新しい関数値を作れます。

```ond title="main.ond"
package main

func offsetBy(value: u32) -> func(u32) -> u32 {
    return func(x: u32) -> u32 { return x + value }
}

func main() {
    var addTwo    = offsetBy(2)
    var result    = addTwo(3)
    var immediate = func(x: u32) -> u32 { return x * 2 }(result)

    if immediate != 10 { trap "unexpected result" }
}
```

`offsetBy(2)`が返した関数は、引数に`2`を足します。\
`addTwo(3)`の結果は`5`で、その値を次の関数リテラルに渡すと`10`になります。\
関数リテラルは作成時に外側の変数の値をコピーし、そのコピーを読み取り専用で参照します。\
外側の変数を共有して更新するには、外側で`p := &x`として参照を作り、関数リテラル内から`*p`を読み書きします。

関数リテラルの詳細は[関数リテラル](../../../../specs/ond/language/v1/expressions.md#関数リテラル)を参照してください。
