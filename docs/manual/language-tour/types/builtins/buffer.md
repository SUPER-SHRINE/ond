# バイトバッファ（buffer）

`alloc`と`free`を使うと、連続したバイト領域の確保と解放のタイミングを指定できます。\
関数の間で`buffer`値を渡しても、各値から同じ領域を読み書きできます。

## 確保した領域を渡す

```ond title="main.ond"
package main

func setHeader(bytes: buffer) {
    bytes[0] = 79
    bytes[1] = 78
    bytes[2] = 68
}

func main() {
    var bytes = alloc(16)
    defer free(bytes)

    setHeader(bytes)
    var length = len(bytes)
    var first = bytes[0]
    _ = length
    _ = first
}
```

`defer free(bytes)`は登録時のバッファを、関数が正常に戻るときに解放します。\
別の変数やデータ構造に同じバッファを保存した場合も、解放後はその領域を使えなくなります。\
使用後も参照をなくすだけではバイト領域が回収されないため、最後の利用に合わせて`free`を呼んでください。

外部機器やinline assemblyにバッファのアドレスを渡すには、`unsafe`内で`bytes as raw *u8`を使います。\
機器から参照される間は領域を保持し、機器側の読み書きが完了してから解放してください。

詳しい成立条件は[Buffer操作](../../../../../specs/ond/language/v1/builtins.md#buffer操作)を参照してください。
