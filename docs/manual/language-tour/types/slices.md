# スライス

スライスの値を代入しても、要素を格納する領域は共有されます。\
要素の値をコピーする[配列](arrays.md)と異なります。

## スライスを作って使う

スライス型は`[]T`と書き、長さと容量を実行時に持ちます。\
要素領域を共有するスライスの例を示します。

```ond title="main.ond"
package main

func main() {
    values := make([]u32, 2, 4)
    values[0] = 7
    values = append(values, 13)

    first, rest := values[0:1], values[1:len(values)]
    _ = first
    _ = rest
}
```

追加後の`values`は`7`、`0`、`13`の順に並び、`len(values)`は`3`、`cap(values)`は`4`です。\
`first`は`7`を含む長さ1の部分スライス、`rest`は`0`と`13`を含む部分スライスです。\
どちらも元の要素領域を共有します。\
長さは[len](../builtins/len.md)、容量は[cap](../builtins/cap.md)、作成は[make](../builtins/make.md)、追加は[append](../builtins/append.md)を参照してください。\
スライス型の規則は[型仕様](../../../../specs/ond/language/v1/types.md#slice)を参照してください。
