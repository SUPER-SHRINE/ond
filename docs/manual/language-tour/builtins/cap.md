# cap

`cap`はスライスが使える要素数を`u32`で返します。\
`len`は現在の長さを返し、`cap`はそのスライスの容量を返します。

## スライスの容量を調べる

```ond title="main.ond"
package main

func main() {
    values := make([]u32, 2, 4)
    var length:   u32 = len(values)
    var capacity: u32 = cap(values)
    _ = length
    _ = capacity
}
```

この例では、`length`が`2`、`capacity`が`4`です。\
スライスの作成と要素追加は[make](make.md)と[append](append.md)、型の例は[スライス](../types/slices.md)を参照してください。\
入力と結果の条件は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#42-sliceに対するlenとcap)で定義されています。
