# 関数の呼び出し

関数呼び出しでは、宣言に合う数と型の引数を左から渡します。

## 関数を呼び出す

関数名の後ろに括弧で引数を並べて呼び出します。

引数は左から順に評価します。\
詳しい条件は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

```ond title="main.ond"
package main

func multiply(value: u32, factor: u32) -> u32 {
    return value * factor
}

func main() {
    var result: u32 = multiply(6, 7)
    _ = result
}
```

`multiply(6, 7)`は`42`を返します。

### 引数を渡す

固定の引数ごとに、対応する型の値を一つ渡します。

### 結果を受け取る

戻り値のない関数も呼び出せます。

引数と呼び出しの型条件は[関数を宣言する](declarations.md#関数を宣言する)に従います。
