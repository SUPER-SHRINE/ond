# 組み込み

`len` は値を受け取り、長さを `u32` で返します。\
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

sliceに適用するとviewの要素数、`string`ではbyte数、mapではentry数を返します。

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
