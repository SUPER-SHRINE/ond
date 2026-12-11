# 宣言

宣言は名前に値や型を結び付けます。\
`var`と`:=`は再代入可能な変数を作り、`const`はcompile-time constantを定め、`type`は基底型と異なる名前付き型を導入します。

変数・定数・型定義の成立条件は[宣言仕様](../../../specs/ond/language/v1/declarations.md#宣言)、名前付き型の同一性は[型仕様](../../../specs/ond/language/v1/types.md#型同一性)を参照してください。

## 変数

`var`で再代入できる変数を宣言します。\
型と初期値を指定すると、宣言した時点で値が決まります。

```ond title="main.ond"
package main

func main() {
    var count: u32
    _ = count

    inferred := 3
    _ = inferred

    var measured = 4
    _ = measured
}
```

### 型を指定する

`var count: u32`のように初期値を省略すると、`count`は型のzero valueで初期化されます。

### 初期値から型を推論する

`inferred := 3`のような短縮宣言については[短縮変数宣言](declarations.md#短縮変数宣言)を参照してください。

### 型の不一致を検出する

次の例では`u32`変数に`bool`値を代入しているためcompile errorになります。

```toml title="broken/ond.toml"
[project]
name = "broken"
```

```ond title="broken/main.ond"
package main

func main() {
    var count: u32 = true
    _ = count
}
```

```toml title="fixed/ond.toml"
[project]
name = "fixed"
[link]
startup = "external"
stack-size = 8192
output = ".ond/target/fixed.bin"
[link.ram]
base = 4096
size = 65536
[link.exit]
mode = "loop"
```

```ond title="fixed/main.ond"
package main

func main() {
    var count: u32 = 1
    _ = count
}
```

宣言の成立条件は[宣言仕様](../../../specs/ond/language/v1/declarations.md#宣言)を参照してください。

## 短縮変数宣言

関数内では`:=`を使って変数を宣言できます。\
右辺の値から型が決まります。

```ond title="main.ond"
package main

func main() {
    count := 3
    count, label := 4, "ready"
    _ = count
    _ = label
}
```

### 名前と型を決める

型文脈がない整数リテラル`3`の既定型は`i32`なので、`count`も`i32`になります。

### 既存の名前と新しい名前

左辺には未宣言の名前が少なくとも1つ必要です。

## 定数

`const`でコンパイル時に決まる値へ名前を付けます。\
定数には評価可能な初期値が必要です。

```ond title="main.ond"
package main

const Limit: u32 = 12
func main() {
    var count: u32 = Limit
    _ = count
}
```

### 型を指定する {#型を指定する-定数}

`Limit: u32`のように型を明記できます。\
初期値から型を推論する書き方もあります。

### 定数を使う

定数は再代入できません。

## 型定義

`type`で既存の型を基底型とする、新しい名前付き型を定義します。

```ond title="main.ond"
package main

type UserId u32

func main() {
    var raw: u32 = 7
    var id: UserId = raw as UserId
    _ = id
}
```

### 名前付き型を定義する

これは`UserId`という別名を作る宣言ではありません。

### 値を変換する

定義型と基底型の値は、型が異なるためそのまま代入せず、変換を記述します。
