# 組み込み

`len` は値を受け取り、長さを `u32` で返します。\
`sizeof` と `alignof` は値ではなく型を受け取り、layout 値を `u32` で返します。\
`thisFile()` と `thisLine()` は引数を取らず、呼出し位置に対応する情報を返します。

引数と定数性の条件は[組み込み仕様](../../../specs/ond/language/v1/builtins.md)を参照してください。

## len

`len(array)` は配列の要素数を `u32` で返します。\
結果はコンパイル時定数です。

```ond title="main.ond"
package main

func main() {
    var values: [3]u8 = [3]u8{1, 2, 3}
    var size:   u32   = len(values)
    _ = size
}
```

### 配列の長さ

`string` に適用すると byte 数を返します。

## sizeof

`sizeof(T)` は型 `T` の size を byte 単位の `u32` で返します。

```ond title="main.ond"
package main

type Pair struct {
    left:  u32
    right: u32
}
func main() {
    var byteCount: u32 = sizeof(Pair)
    _ = byteCount
}
```

### 型の size と layout

括弧内には値ではなく型を書きます。\
型の size 上限、field 配置、padding の規則は [Data Layout](../../../specs/ond/targets/kagura-v1/machine.md#5-data-layout) を参照してください。

builtin は[組み込み仕様](../../../specs/ond/language/v1/builtins.md#組み込み構文)で確認できます。

## alignof

`alignof(T)` は型 `T` の alignment を `u32` で返します。

```ond title="main.ond"
package main

func main() {
    var alignment: u32 = alignof(u32)
    _ = alignment
}
```

### 型の alignment

括弧内には値ではなく型を書きます。\
型layoutの具体値は target の data layout で定まります。

builtinは[組み込み仕様](../../../specs/ond/language/v1/builtins.md#組み込み構文)を参照してください。

## thisFile

`thisFile()` は、呼出しを書いた source file の論理 path を `string` で返します。

```ond
func main() {
    var sourcePath: string = thisFile()
    var firstByte:  u8     = sourcePath[0]
}
```

subpackage の path には区切りとして `/` を使います。

pathの決定規則は[組み込み仕様](../../../specs/ond/language/v1/builtins.md#6-thisfile)を参照してください。

## thisLine

`thisLine()` は現在の source 行番号を `u32` で返します。

```ond title="main.ond"
package main

func main() {
    var line: u32 = thisLine()
    _ = line
}
```

### source上の位置

この builtin は現在の source 位置を表します。\
実行時に別の source file の位置を問い合わせる関数ではありません。

builtin の契約は[組み込み仕様](../../../specs/ond/language/v1/builtins.md#組み込み関数)を参照してください。
