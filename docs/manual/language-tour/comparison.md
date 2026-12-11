# 比較演算子

組み込み比較演算は`bool`を返します。\
数値の比較では両辺に同じ型を使い、順序比較は数値型に適用します。\
等値比較は数値型のほか`bool`、`string`、同じmanaged reference型にも使えます。\
関数型とinterface型は`nil`との等値比較ができます。

比較の条件は[式仕様](../../../specs/ond/language/v1/expressions.md#式と評価順)を参照してください。

## 等値比較 `==`

`==`は二つの値が等しいかを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var expected: i32  = 12
    var actual:   i32  = 12
    var matches:  bool = expected == actual
    _ = matches
}
```

## 不等値比較 `!=`

`!=`は二つの値が異なるかを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var expected: i32  = 12
    var actual:   i32  = 9
    var changed:  bool = expected != actual
    _ = changed
}
```

## 小なり比較 `<`

`<`は左辺が右辺より小さいかを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var current: i32  = 4
    var limit:   i32  = 10
    var below:   bool = current < limit
    _ = below
}
```

## 小なりイコール比較 `<=`

`<=`は左辺が右辺以下かを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var current: i32  = 10
    var limit:   i32  = 10
    var inRange: bool = current <= limit
    _ = inRange
}
```

### 等しい場合を含める

両辺が等しい場合も条件は真です。

## 大なり比較 `>`

`>`は左辺が右辺より大きいかを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var score:   i32  = 18
    var passing: i32  = 15
    var passed:  bool = score > passing
    _ = passed
}
```

## 大なりイコール比較 `>=`

`>=`は左辺が右辺以上かを比較し、`bool`を返します。

```ond title="main.ond"
package main

func main() {
    var score:   i32  = 15
    var passing: i32  = 15
    var passed:  bool = score >= passing
    _ = passed
}
```

### 等しい場合を含める {#等しい場合を含める-大なりイコール比較-}

両辺が等しい場合も条件は真です。
