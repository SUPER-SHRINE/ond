# 構造体

構造体は名前付きフィールドをまとめた型です。\
値を代入すると、構造体のフィールド値がコピーされます。

## 名前付き構造体を定義して使う

`Point`は`i32`型の`x`と`y`を持つ構造体型です。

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

### フィールドを定義する

各フィールドに名前と型を指定します。

### 構造体を埋め込む

`type Box struct { Point }`のように書くと、`Box`は`Point`型のフィールド`Point`を持ちます。\
値を指定するときは`Box{Point: Point{x: 1}}`、フィールドを辿るときは`box.Point.x`と書きます。\
`x`が最も浅い位置で一意に選べる場合は`box.x`とも書けます。

埋め込みフィールドを選択する条件は[型仕様](../../../../specs/ond/language/v1/types.md#structの埋め込み)を参照してください。

### 構造体リテラルで初期化する

構造体リテラルでは型名とフィールド名を指定します。\
省略したフィールドはその型のゼロ値になります。

### サイズを確認する

Kagura向けの[サイズ上限](../../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout)には、末尾のパディングも含まれます。

## フィールドを読む・更新する

`.`でフィールドを選択し、値を読んだり更新したりします。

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

`point.x`で`x`の値を読み、`point.x = 5`で更新します。

## 無名構造体型を使う

型注釈には、名前を定義せずに無名構造体型を直接書けます。

```ond title="main.ond"
package main

func main() {
    var p: struct { x: i32; y: i32 }
    p.x = 3
    _ = p.x
}
```

`p.x`に`3`を代入した後も、`p.y`はゼロ値の`0`のままです。

構造体リテラルでは`Point{x: 3, y: 4}`のように構造体型の名前を使います。\
定義型の宣言は[定義型](defined-types.md)、構造体の型条件は[型仕様](../../../../specs/ond/language/v1/types.md#配列とstruct)を参照してください。
