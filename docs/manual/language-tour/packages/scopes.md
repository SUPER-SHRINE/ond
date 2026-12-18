# スコープ

関数やブロックの内側では、外側と同じ名前を宣言できます。\
内側の名前が有効な範囲では外側の名前を隠します。

## 宣言名を参照する範囲

パッケージスコープでは同じpackage内の宣言を参照できます。\
内側ブロックの宣言は外側の同名宣言を隠します。

スコープは宣言名を参照できる範囲です。

```ond title="main.ond"
package main

var value: u32 = 1

func main() {
    _ = value
    var value: u32 = 2
    {
        var value: u32 = 3
        _ = value
    }
    _ = value
}
```

スコープの規則は[名前とスコープ仕様](../../../../specs/ond/language/v1/names-and-scopes.md#scopeとshadowing)を参照してください。
