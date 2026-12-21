# マップ

`map[K]V`は、型`K`のキーと型`V`の値を対応づけます。\
キーの型には比較可能な型を指定します。

## 初期値を持つマップを作る

`scores := map[u32]string{1: "Aki", 2: "Ren"}`のように、型とキー・値の組を書いて初期化できます。\
要素を後から追加する場合は、`map[u32]string{}`または[make](../builtins/make.md)で空のマップを作ります。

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
`nil`のマップに対して要素の読み取りと削除はできますが、要素に書き込むと実行が停止します。\
`scores = map[u32]string{}`のように変数に新しい空のマップを代入すると、要素を書き込めます。

型条件とキーの照合は[型仕様](../../../../specs/ond/language/v1/types.md#map)、リテラルの評価順と重複キーは[マップリテラル](../../../../specs/ond/language/v1/types.md#mapリテラル)、登録・参照・削除の動作は[マップ操作](../../../../specs/ond/language/v1/builtins.md#map操作)を参照してください。
