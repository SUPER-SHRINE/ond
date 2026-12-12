# 組み込み

`len` は値を受け取り、長さを `u32` で返します。\
`sizeof` と `alignof` は値ではなく型を受け取り、layout 値を `u32` で返します。\
`here()` は引数を取らず、書かれた位置を示す診断用の文字列を返します。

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

## here

`here()` は、エラー報告やログにsource位置を添えるときに使えます。

```ond title="main.ond"
package main

func main() {
    var location: string = here()
    _ = location
}
```

project名が `game` の場合、表示例は `game/main.ond [4]` です。診断文などにそのまま添えて使います。\
位置と定数式に関する契約は[組み込み仕様](../../../specs/ond/language/v1/builtins.md#6-here)を参照してください。
