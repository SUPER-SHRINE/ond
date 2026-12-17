# 算術演算子

## 共通する型規則

単項の`+`と`-`は一つの数値operandを受け取り、その型の値を返します。\
組み込み数値演算は、二項の `+`、`-`、`*`、`/` は同じ数値型の値を受け取り、その型の値を返します。\
対象は整数、浮動小数点数、固定小数点数です。\
`%` は整数型と固定小数点型に適用し、浮動小数点型には適用しません。

各型の演算値、丸め、overflow、除数が 0 の場合の動作は[整数演算](../../../../specs/ond/language/v1/runtime-behavior.md#integer-arithmetic)、[浮動小数点演算](../../../../specs/ond/language/v1/runtime-behavior.md#floating-point-arithmetic)、[固定小数点演算](../../../../specs/ond/language/v1/runtime-behavior.md#fixed-point-arithmetic)に定められています。

## 単項プラス `+`

単項の `+` は一つの数値の符号を保ちます。

```ond title="main.ond"
package main

func main() {
    value := 8
    _ = +value // 8
}
```

## 単項マイナス `-`

単項の `-` は一つの数値の符号を反転します。

```ond title="main.ond"
package main

func main() {
    value := 8
    _ = -value // -8
}
```

## 加算 `+`

```ond title="main.ond"
package main

func main() {
    _ = 12 + 5 // 17
}
```

## 減算 `-`

```ond title="main.ond"
package main

func main() {
    _ = 20 - 7 // 13
}
```

## 乗算 `*`

```ond title="main.ond"
package main

func main() {
    _ = 6 * 4 // 24
}
```

## 除算 `/`

```ond title="main.ond"
package main

func main() {
    _ = 17 / 5 // 3
}
```

## 剰余 `%`

```ond title="main.ond"
package main

func main() {
    _ = 17 % 5 // 2
}
```
