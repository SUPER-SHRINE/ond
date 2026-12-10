# struct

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

## fieldを定義する

`Point`は`x`と`y`という`i32` fieldを持ちます。\
\
各fieldに名前と型を指定します。

## structを埋め込む

たとえば `type Box struct { Point }` と書くと、`Box` は `Point` 型のfield `Point` を持ちます。\
初期値を指定するときは `Box{Point: Point{x: 1}}`、fieldを辿るときは `box.Point.x` と書きます。\
`x` が選択できる最も浅い深さで一意なら、`box.x` とも書けます。

埋め込みfieldとselectorの条件は[型仕様](../../../../specs/ond/language/v1/types.md#structの埋め込み)を参照してください。

## 値を初期化する

struct literalではfield名を指定します。\
\
fieldを省略した場合、そのfieldは型のzero valueになります。

## 構造体のサイズを調べる

構造体の占有サイズは`sizeof(T)`で確認できます。\
Kagura向けの[サイズ上限](../../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)は、末尾のパディングを含むサイズに対する制約です。

共通manifestとcompile/linkは[最初のプログラム](../../getting-started/first-program.md)、structの型規則は[型仕様](../../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。
