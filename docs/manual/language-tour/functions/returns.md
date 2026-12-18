# 戻り値

関数は宣言した型の値を呼び出し元へ返します。

## 値を返す

`return`は関数の実行を終え、宣言された戻り値を呼び出し元へ返します。

```ond title="main.ond"
package main

func double(value: u32) -> u32 {
    return value * 2
}

func main() {
    var result: u32 = double(5)
    _ = result
}
```

### 戻り値の型

returnする値の型は関数宣言の戻り値型に一致させます。

### 戻り値のない関数

戻り値の型を省略した関数は値を返しません。\
returnで値を返す場合は、関数のシグネチャに戻り値型が必要です。

return規則は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

## 複数の値を返す

関数は固定個数の値を複数返せます。\
戻り値型を括弧内に列挙します。

```ond title="main.ond"
package main

func bounds(value: u32) -> (u32, u32) {
    return 0, value
}

func main() {
    low, high := bounds(8)
    _ = low
    _ = high
}
```

### 値を並べて返す

returnする値の数と型は宣言と対応します。

### 呼び出し結果を受け取る

複数戻り値の呼び出しは、同数の左辺へ展開できます。

複数戻り値の規則は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。
