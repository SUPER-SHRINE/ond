# switch

一つの`case`に複数の値を指定でき、`fallthrough`で次の節へ進めます。

## 値で分ける（switch）

`switch`は一つの`case`に複数の値を指定でき、`fallthrough`で次の節へ進めます。\
一つの`case`で複数の定数値を扱うときは、値をコンマで区切ってください。

```ond title="main.ond"
package main

func score(level: u32) -> u32 {
    var points: u32 = 0

    switch level {
    case 1, 2:
        points = 10
        fallthrough
    case 3:
        points += 5
    default:
        points = 1
    }

    return points
}

func main() {
    _ = score(2) // 15
    _ = score(3) // 5
    _ = score(9) // 1
}
```

`case`の条件と制御の流れは[文仕様](../../../../specs/ond/language/v1/statements.md#switch)を参照してください。
