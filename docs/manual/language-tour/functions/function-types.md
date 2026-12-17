# 関数型と関数値

名前のない関数型は宣言や引数に直接書けます。\
繰り返し使う型には`type`で名前を付けられます。

[関数リテラル](function-literals.md)では無名関数値の作り方を、[可変長引数を受け取る](variadic-arguments.md#可変長引数を受け取る)では可変長関数の呼び出し方を説明します。

## 無名関数型を使う

`func(u32) -> u32`は`u32`を1つ受け取り、`u32`を返す関数型です。\
この型は、`type`で名前を付けずに変数や引数へ直接書けます。

```ond title="main.ond"
package main

func main() {
    var handler: func(u32) -> u32 = double
    _ = handler
}

func double(value: u32) -> u32 {
    return value * 2
}
```

この例では、名前が付いているのは関数`double`で、変数`handler`の型は無名関数型です。

関数型は引数型の列、戻り値型の列、可変長引数の有無で決まり、引数名は型に含まれません。\
名前付き関数も関数リテラルも、対応する関数型の値として使えます。

## 関数型に名前を付ける

`type Handler func(u32) -> u32`のように関数型へ名前を付けると、その名前を型注釈に使えます。

```ond title="main.ond"
package main

type Handler func(u32) -> u32

func double(value: u32) -> u32 {
    return value * 2
}

func main() {
    var f: func(u32) -> u32 = double
    var handler: Handler = f as Handler
    _ = handler
}
```

この例では、`f`と`Handler`のシグネチャが一致するため、`f as Handler`で[定義型](../types/defined-types.md)の値に変換できます。\
変換が成り立つ条件は[型変換](../types/conversions.md)を参照してください。

関数型のゼロ値は`nil`です。\
`f == nil`または`f != nil`で値を調べられます。
