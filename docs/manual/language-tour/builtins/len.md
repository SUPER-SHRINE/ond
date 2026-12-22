# len

`len`は配列の要素数、スライスの長さ、文字列やバッファのバイト数、マップの件数を`u32`で返します。\
入力ごとの条件は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#4-len)を参照してください。

## 長さを調べる

`len(array)`は配列の要素数をコンパイル時定数として返します。

```ond title="main.ond"
package main

func main() {
    var values: [3]u8 = [3]u8{1, 2, 3}
    var size:   u32   = len(values)
    _ = size
}
```

### 型ごとに数えるもの

| 型 | 数えるもの | 例と結果 |
| --- | --- | --- |
| [配列](../types/arrays.md) | 要素数 | `len([3]u8{1, 2, 3})`は`3`（コンパイル時定数） |
| [スライス](../types/slices.md) | 長さ | `len(make([]u32, 2, 4))`は`2`（実行時） |
| [文字列（string）](../types/builtins/strings.md) | バイト数 | `len("日本語")`は`9`（コンパイル時定数） |
| [マップ](../types/maps.md) | 登録された件数 | `len(make(map[u32]string, 4))`は`0`（実行時） |
| [バイトバッファ](../types/builtins/buffer.md) | バイト数 | `b := alloc(3)`で確保した`b`の`len(b)`は`3`（実行時） |

スライス、マップ、バッファの長さは実行時に決まります。\
配列と文字列リテラルの長さはコンパイル時定数です。
