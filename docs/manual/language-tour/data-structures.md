# データ構造

配列とstructは値をまとめるaggregate型で、代入では値をcopyします。\
sliceはbacking storageのviewで、代入しても要素storageを共有します。\
配列とsliceはindex、structはfield名で要素を選びます。

型の構成、copyとindex条件は[型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。

## 配列

配列は要素数と要素型が固定された値です。\
型は`[N]T`の形で書きます。

```ond title="main.ond"
package main

func main() {
    var scores: [3]u32 = [3]u32{8, 13, 21}
    _ = scores[0]
}
```

### 要素型と長さ

`[3]u32`は`u32`要素を3個持ちます。\
配列値は代入時に値としてcopyされます。

## Slice

slice型は`[]T`と書き、長さと容量を実行時に持つviewです。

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

`make`で作った要素はzero valueです。\
容量を省略するとlengthと同じ値になります。\
`append`は追加後のsliceを返すため、その結果を代入します。\
`s[lo:hi]`は既存要素を共有するviewです。

### 初期値を並べる

`[3]u32{8, 13, 21}`で要素を順に初期化します。\
要素を省略した場合はzero valueになります。

配列型は[型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。

## struct

`struct`は複数の名前付きfieldをまとめた型です。

```ond title="main.ond"
package main

type Point struct {
    x: i32
    y: i32
}

func main() {
    var origin: Point = Point{x: 0, y: 0}
    _ = origin.x
}
```

### fieldを定義する

`Point`は`x`と`y`という`i32` fieldを持ちます。\
各fieldに名前と型を指定します。

### structを埋め込む

たとえば `type Box struct { Point }` と書くと、`Box` は `Point` 型のfield `Point` を持ちます。\
初期値を指定するときは `Box{Point: Point{x: 1}}`、fieldを辿るときは `box.Point.x` と書きます。\
`x` が選択できる最も浅い深さで一意なら、`box.x` とも書けます。

埋め込みfieldとselectorの条件は[型仕様](../../../specs/ond/language/v1/types.md#structの埋め込み)を参照してください。

### 値を初期化する

struct literalではfield名を指定します。\
fieldを省略した場合、そのfieldは型のzero valueになります。

### 構造体のサイズを調べる

構造体の占有サイズは`sizeof(T)`で確認できます。\
Kagura向けの[サイズ上限](../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)は、末尾のパディングを含むサイズに対する制約です。

structの型規則は[型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。

## field access

`.`でstruct値のfieldを読み書きします。

```ond title="main.ond"
package main

type Point struct {
    x: i32
    y: i32
}

func main() {
    var point: Point = Point{x: 2, y: 3}
    point.x = 5
    _ = point.x + point.y
}
```

### fieldを読む

`point.x`はx fieldの値を読みます。

### fieldを更新する

`point.x = 5`のように、代入可能なstruct値のfieldへ新しい値を格納できます。

fieldの型と配置は[型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。

## index access

`[index]`で配列の要素を読み書きします。

```ond title="main.ond"
package main

func main() {
    var values: [3]u32 = [3]u32{4, 8, 12}
    values[1] = 9
    _ = values[0] + values[1]
}
```

### 要素を読む

builtin配列では定数indexの範囲をcompile時に検査し、動的indexを実行時にbounds checkします。

配列indexの成立条件と範囲外の動作は[配列の型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)に従います。

### 要素を更新する

builtin配列indexの型条件と範囲外動作は[型仕様](../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。
