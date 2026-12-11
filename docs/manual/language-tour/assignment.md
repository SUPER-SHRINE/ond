# 代入

単純代入は左辺の代入可能な場所へ型に適合する値を格納します。\
複合代入は対応する二項演算を使って同じ場所を更新します。\
`++`と`--`は整数、浮動小数点、固定小数点の値に使う後置文で、式の値は生成しません。

成立条件と評価順は[文仕様](../../../specs/ond/language/v1/statements.md#静的成立条件)、`++`と`--`の型条件は[宣言仕様](../../../specs/ond/language/v1/declarations.md#宣言)を参照してください。

## 代入

`=`で変数へ値を代入します。\
左辺は代入可能な場所、右辺はその型に適合する値にします。

```ond title="main.ond"
package main
func main() {
    var count: u32 = 2
    count = 5
    _ = count
}
```

### 複数戻り値

関数の戻り値が複数ある場合の代入については[複数戻り値](functions.md#複数戻り値)を参照してください。

## 複合代入

複合代入は二項演算と代入を一つの文にまとめます。

```ond title="main.ond"
package main
func main() {
    var count: u32 = 3
    count += 4
    count *= 2
    _ = count
}
```

### 対応する演算子

`+=`や`*=`のほか、`-=`, `/=`, `%=`, `&=`, `|=`, `^=`, `&^=`, `<<=`, `>>=`を使えます。\
各式は対応する演算の型条件を満たす必要があります。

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
