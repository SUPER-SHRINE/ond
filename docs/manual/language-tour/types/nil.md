# nil

`nil`は次の4種類の型で使うゼロ値です。\
代入や比較などで型を決める文脈が必要で、型が定まらない`nil`はコンパイルエラーになります。

| 型の種類 | 型の例 | 例の型が取り得る値 |
| --- | --- | --- |
| 参照型（`*T`） | `*u32` | `nil`または`u32`の値への参照 |
| 関数型 | `func()` | `nil`または引数も戻り値もない関数値 |
| [インターフェース](interfaces.md) | `Reader` | `nil`または`Reader`の要件を満たす値を`Reader`に変換した結果 |
| [マップ](maps.md) | `map[u32]string` | `nil`またはキーと値の対応関係 |

## 型を指定してnilを使う

型注釈によって`nil`を`*u32`として使う例です。

```ond title="main.ond"
package main

func main() {
    var address: *u32 = nil
    var other:   *u32 = nil

    var same: bool = address == other
    if address != nil {
        _ = *address
    }
    _ = same
}
```

`address`と`other`はどちらも`nil`なので、`same`の値は`true`です。\
この例では`address != nil`が`false`になり、`*address`の読み取りをスキップします。\
参照・関数・interfaceのnil条件は[型仕様のnil規則](../../../../specs/ond/language/v1/types.md#nilとpointer)、[関数型](../../../../specs/ond/language/v1/types.md#関数型)、[interface](../../../../specs/ond/language/v1/types.md#interface)を参照してください。

`nil`の参照先を読み取ろうとすると、実行時にトラップで停止します。\
詳しい動作は[managed referenceの仕様](../../../../specs/ond/language/v1/runtime-behavior.md#managed-reference)で定義されています。
