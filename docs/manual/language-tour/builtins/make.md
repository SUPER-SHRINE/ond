# make

`make`は、スライスまたはマップを初期化して作ります。\
どちらも省略可能な引数を持ちますが、引数の意味は型ごとに異なります。

## スライスを作る

```ond title="main.ond"
package main

func main() {
    values := make([]u32, 2, 4)
    var valueCount: u32 = len(values)
    var valueCapacity: u32 = cap(values)
    _ = valueCount
    _ = valueCapacity
}
```

スライスは`make([]T, length[, capacity])`と書きます。\
容量を省略すると長さと同じ値になり、長さは容量以下でなければなりません。\
各要素は`T`のゼロ値で初期化されます。\
長さと容量の型はどちらも`u32`です。\
この例では`len(values)`が`2`、`cap(values)`が`4`です。

## マップを作る

マップはOnd 0.6.0より後の開発版で利用できます。

```ond title="main.ond"
package main

func main() {
    counts := make(map[u32]u32, 8)
    var entryCount: u32 = len(counts)
    _ = entryCount
}
```

マップは`make(map[K]V[, hint])`と書きます。\
`hint`は初期格納領域を決めるための`u32`の目安で、マップの件数や長さではありません。\
この例では、作成直後の`len(counts)`は`0`です。

スライス型は[スライス](../types/slices.md)、マップ型と要素操作は[マップ](../types/maps.md)を参照してください。\
型ごとの引数と結果は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#51-make)と[マップ操作](../../../../specs/ond/language/v1/builtins.md#map操作)で定義されています。
