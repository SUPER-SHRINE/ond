# 定数

`const`でコンパイル時に値が決まる定数を宣言します。

## 定数を宣言して使う

`Limit`は`u32`型の定数で、`count`はその値で初期化される再代入可能な変数です。

```ond title="main.ond"
package main

const Limit: u32 = 12
func main() {
    var count: u32 = Limit
    _ = count
}
```

`count`には後から別の値を代入できますが、定数`Limit`の値は変更できません。

`const MaxRetries = 3`のように型を省略すると、整数リテラル`3`から`MaxRetries`の型が`i32`と推論されます。

定数の成立条件は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#宣言)で定義されています。
