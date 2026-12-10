# 不等値比較 `!=`

`!=`は二つの値が異なるかを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var expected: i32 = 12
    var actual: i32 = 9
    var changed: bool = expected != actual
    _ = changed
}
```

## 異なる値を見つける

例では12と9が異なるため、`changed`は`true`になります。

## operand型

数値は同じ型同士で比較します。\
\
`bool`、同じmanaged reference型、文字列にも使えます。関数値を比較する場合は相手に`nil`を指定します。

この例の共通manifestとcompile/link手順は[最初のプログラム](../../../getting-started/first-program.md)を参照してください。

比較の条件は[式仕様](../../../../../specs/ond/language/v1/expressions.md#式と評価順)を参照してください。
