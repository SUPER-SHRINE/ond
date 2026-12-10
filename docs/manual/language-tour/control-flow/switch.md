# switch

`switch`は式の値に応じて`case`を選びます。\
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

この例では、`level`が`2`のときに`fallthrough`へ到達し、直後の節の本体も実行します。\
`level`が`3`のときは、その節の本体から実行が始まります。\
どの`case`にも一致しない`9`では`default`を実行します。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、`case`の条件と制御の流れは[文仕様](../../../../specs/ond/language/v1/statements.md#switch)を参照してください。
