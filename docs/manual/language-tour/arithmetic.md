# 算術演算子

## 共通する型規則

- このページで扱う組み込み数値演算では、二項の `+`、`-`、`*`、`/` は同じ数値型の値を受け取り、その型の値を返します
- 対象は整数、浮動小数点数、固定小数点数です
- `%` は整数型と固定小数点型に適用し、浮動小数点型には適用しません
- 単項の`+`と`-`は一つの数値operandを受け取り、その型の値を返します

各型の演算値、丸め、overflow、除数が 0 の場合の動作は[整数演算](../../../specs/ond/language/v1/runtime-behavior.md#integer-arithmetic)、[浮動小数点演算](../../../specs/ond/language/v1/runtime-behavior.md#floating-point-arithmetic)、[固定小数点演算](../../../specs/ond/language/v1/runtime-behavior.md#fixed-point-arithmetic)に定められています。

## 加算 `+`

```ond title="main.ond"
package main

func main() {
    var left:  i32 = 12
    var right: i32 = 5
    var total: i32 = left + right // 17
    _ = total
}
```

## 減算 `-`

```ond title="main.ond"
package main

func main() {
    var total:     i32 = 20
    var used:      i32 = 7
    var remaining: i32 = total - used // 13
    _ = remaining
}
```

## 乗算 `*`

```ond title="main.ond"
package main

func main() {
    var width:  u32 = 6
    var height: u32 = 4
    var area:   u32 = width * height // 24
    _ = area
}
```

## 除算 `/`

```ond title="main.ond"
package main

func main() {
    var dividend: i32 = 17
    var divisor:  i32 = 5
    var quotient: i32 = dividend / divisor // 3
    _ = quotient
}
```

## 剰余 `%`

```ond title="main.ond"
package main

func main() {
    var dividend:  i32 = 17
    var divisor:   i32 = 5
    var remainder: i32 = dividend % divisor // 2
    _ = remainder
}
```

## 単項プラス `+`

単項の `+` は一つの数値の符号を保ちます。

```ond title="main.ond"
package main

func main() {
    var value: i32 = 8
    var same:  i32 = +value // 8
    _ = same
}
```

## 単項マイナス `-`

単項の `-` は一つの数値の符号を反転します。

```ond title="main.ond"
package main

func main() {
    var value:    i32 = 8
    var negative: i32 = -value // -8
    _ = negative
}
```
