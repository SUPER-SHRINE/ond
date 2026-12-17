# 定義型

`type A u32`は、組み込み型`u32`を基底型とする定義型（defined type）`A`を宣言します。\
同じ`u32`を基底型に選んでも、宣言ごとに異なる型ができます。

## 基底型から定義型を作る

次の例では、`UserId`を基底型`u32`とは別の型として宣言し、`raw`を`as UserId`で明示的に変換しています。

```ond title="main.ond"
package main

type UserId u32

func main() {
    var raw: u32 = 7
    var id: UserId = raw as UserId
    _ = id
}
```

変換できる型の条件は[型変換](conversions.md)で説明します。

## 型の取り違えを検出する

`GetUser`は`UserId`を受け取るため、件数を表す`u32`の`count`をそのまま渡すとコンパイルエラーになります。\
ユーザーIDを表す`id: UserId`を`GetUser(id)`に渡せば、関数が要求する型と一致します。

```ond
package main

type UserId u32

type User struct {
    Id:   UserId
    Name: string
}

func GetUser(id: UserId) -> *User {
    user := &User{Id: id}
    // 何らかの処理
    return user
}

func main() {
    var id: UserId = 5
    _ = GetUser(id) // OK

    var count: u32 = 5
    _ = GetUser(count) // コンパイルエラー
}
```

## 無名型と定義型を見比べる

無名型は型注釈に構造を直接書き、定義型はその構造に宣言固有の型名を付けます。\
構造が同じでも、無名型と定義型は同じ型ではありません。

| 種類 | 無名型の書き方 | 定義型の宣言 |
| --- | --- | --- |
| [構造体](structs.md) | `struct { x: i32; y: i32 }` | `type Point struct { x: i32; y: i32 }` |
| [関数型と関数値](../functions/function-types.md) | `func(u32) -> u32` | `type Handler func(u32) -> u32` |
| [インターフェース](interfaces.md) | `interface { Read() -> u32 }` | `type Reader interface { Read() -> u32 }` |

定義型の宣言と型同一性は[型仕様](../../../../specs/ond/language/v1/types.md#型)を参照してください。
