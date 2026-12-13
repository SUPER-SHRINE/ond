# operator定義

custom operatorは同じpackageで定義する名前付き型の構文です。\
operand数とkindで候補を選び、適合する定義がなければunderlying typeの組み込み演算を使います。\
単項と二項はoperand数で区別します。

宣言signatureと解決条件は[operator仕様](../../../specs/ond/language/v1/expressions.md#user-defined-operator)を参照してください。

## 算術operator定義

```ond title="main.ond"
package main

type Count struct { value: i32 }

operator (left: Count) +(right: Count) -> Count {
    return Count{value: left.value + right.value}
}

func main() {
    var sum: Count = Count{value: 20} + Count{value: 22}
    _ = sum.value
}
```

### operatorを宣言する

operatorの宣言はreceiver型と同じpackageに置きます。
