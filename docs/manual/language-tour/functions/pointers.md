# 関数値とラムダ

トップレベルの関数や関数リテラルは、変数に格納したり、引数や戻り値として渡したりできます。

```ond
package main

func offsetBy(value: u32) -> func(u32) -> u32 {
    return func(x: u32) -> u32 { return x + value }
}

func main() {
    var addTwo = offsetBy(2)
    var result = addTwo(3)
    var immediate = func(x: u32) -> u32 { return x * 2 }(result)
    if immediate != 10 { trap "unexpected result" }
}
```

関数リテラルは、作成した時点で外側の局所変数の値をコピーします。そのコピーは読み取り専用です。外側の変数を共有するには、外側で`p := &x`とし、関数リテラルから`*p`を読み書きします。

関数型のzero valueは`nil`です。`f == nil`または`f != nil`で調べられます。captureと呼出しの詳細は[関数リテラル](../../../../specs/ond/language/v1/expressions.md#関数リテラル)を参照してください。
