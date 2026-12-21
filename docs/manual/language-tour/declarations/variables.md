# 変数

`var`で宣言した変数には、後から別の値を代入できます。\
関数内で`:=`を使う方法は[関数内で短縮変数宣言を使う](#関数内で短縮変数宣言を使う)を参照してください。

## varで変数を宣言する

`var count: u32`のように型を指定し、初期値を省略すると、`count`は`u32`のゼロ値`0`で初期化されます。\
`var measured = 4`のように型を省略すると、初期値から型が推論されます。\
整数リテラル`4`の既定型は`i32`なので、`measured`も`i32`になります。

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

### 型の不一致を修正する

`var count: u32 = true`は、`u32`型の変数に`bool`型の初期値を指定しているため、コンパイルエラーになります。\
初期値を`1`に変えれば、`var count: u32 = 1`として宣言できます。

<details>
<summary>エラーになる例と修正例を開く</summary>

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

</details>

`var`の初期化と型の条件は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#宣言)、初期値を省略した変数は[実行時動作](../../../../specs/ond/language/v1/runtime-behavior.md#宣言値の初期化とcopy)を参照してください。

## 関数内で短縮変数宣言を使う

関数内では`:=`で変数を宣言し、右辺の値から型を決められます。

```ond title="main.ond"
package main

func main() {
    count := 3
    count, label := 4, "ready"
    _ = count
    _ = label
}
```

型文脈がない整数リテラル`3`は既定型の`i32`となり、`count`も`i32`です。\
短縮変数宣言では、左辺に新しい名前を少なくとも1つ含めます。\
`count, label := 4, "ready"`では、既存の`count`に値を代入し、新しい`label`を宣言します。\
既存の変数だけを更新するときは、[代入](../assignment/simple.md)の`=`を使います。

短縮変数宣言の成立条件は[宣言仕様](../../../../specs/ond/language/v1/declarations.md#宣言)と[スコープ規則](../../../../specs/ond/language/v1/names-and-scopes.md#scopeとshadowing)で定義されています。

## グローバル変数の初期化

Ond 0.8.0では、パッケージレベルの`var`の初期値に、定数、配列・構造体・スライス・マップのリテラル、長さなどを定数で指定した`make`、グローバル変数や配列・構造体リテラルのアドレスを使えます。\
下の例では`selected`が、後で宣言する配列`table`の2番目の要素を指します。

```ond title="main.ond"
package main

type Settings struct { Limit: u32 }

var selected = &table[1]
var table = [2]u32{5, 8}
var settings = &Settings{Limit: 10}
var samples = []u32{1, 2, 3}
var buffer = make([]u32, 2, 4)
var counts = map[u32]u32{0: 1}

func main() {
    counts[*selected] = settings.Limit + samples[0] + buffer[0]
}
```

初期値を省略したグローバル変数は型のゼロ値を持ちます。\
グローバル変数の値を読んだり、通常の関数を呼び出したりする処理は、`main`などの関数に書いてください。\
詳しくは[パッケージレベルの変数の初期値](../../../../specs/ond/language/v1/execution.md#パッケージレベルの変数の初期値)を参照してください。
