# 関数の宣言

関数宣言には、呼び出しに必要な引数の型と戻り値の型を記します。

## 関数を宣言する

`func`の後に関数名と引数の一覧を書きます。\
この例の`add`は2つの`u32`を受け取り、その和を`u32`で返します。

```ond title="main.ond"
package main

func add(left: u32, right: u32) -> u32 {
    return left + right
}

func main() {
    var total: u32 = add(3, 4)
    _ = total
}
```

### 関数本体

関数本体は`{`と`}`で囲むブロックです。\
[戻り値](returns.md)のある関数では、正常に終了する各経路で`return`を使って値を返します。\
`trap`で停止する経路では、値を返す必要はありません。

宣言規則は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。
