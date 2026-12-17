# インクリメントとデクリメント

`++`と`--`は数値型の変数を1増減する後置文で、値を返しません。\
`++`と`--`は整数、浮動小数点数、固定小数点数の変数に使えます。\
型条件は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#宣言)を参照してください。

## インクリメント

`++`は数値型の変数を1増やす後置文です。

```ond title="main.ond"
package main
func main() {
    var count: u32 = 0
    count++
    _ = count
}
```

## デクリメント

`--`は数値型の変数を1減らす後置文です。

```ond title="main.ond"
package main
func main() {
    var count: u32 = 2
    count--
    _ = count
}
```
