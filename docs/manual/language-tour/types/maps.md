# マップ

`map[K]V`は、型`K`のキーと型`V`の値を対応づけます。\
キーの型には比較可能な型を指定します。

## 要素を登録・参照して削除する

```ond title="main.ond"
package main

func main() {
    scores := make(map[u32]string, 4)
    scores[1] = "Aki"
    name, found := scores[1]
    missing, exists := scores[2]
    delete(scores, 1)
    var count: u32 = len(scores)
    _ = name
    _ = found
    _ = missing
    _ = exists
    _ = count
}
```

`scores[1] = "Aki"`でキー`1`に名前を登録し、`scores[1]`で読み取ります。\
2つ目の戻り値は、キーが登録されているかどうかを示す`bool`です。\
キー`1`では`"Aki"`と`true`、未登録のキー`2`では文字列のゼロ値`""`と`false`が得られます。\
[delete](../builtins/delete.md)でキー`1`を削除すると、[len](../builtins/len.md)で調べた件数は`0`です。

マップのゼロ値は[`nil`](nil.md)です。\
`nil`のマップでも読み取りや削除はできますが、書き込むと実行が停止します。\
要素を登録する前に[make](../builtins/make.md)で空のマップを作ってください。

型条件とキーの照合は[型仕様](../../../../specs/ond/language/v1/types.md#map)、登録・参照・削除の動作は[マップ操作](../../../../specs/ond/language/v1/builtins.md#map操作)を参照してください。
