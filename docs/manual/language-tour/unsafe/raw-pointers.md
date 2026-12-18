# rawポインタ

`raw *T`は型`T`の値へアクセスするバスアドレスを保持します。

## rawポインタを扱う

通常のOndの値を指すときは、参照型`*T`を使います。\
`raw *T`は型`T`の値にアクセスするバスアドレスを保持します。参照先の有効範囲や生存期間は管理されません。

`raw *T`の宣言や受け渡しは`unsafe`の外でもできます。\
アドレス変換、参照外し、添字による読み書きには`unsafe`ブロックが必要です。\
これらの操作条件は[型仕様](../../../../specs/ond/language/v1/static-checking.md#型)、targetが定めるアドレス・alignment・アクセス範囲は[Kagura machine仕様](../../../../specs/ond/targets/kagura-v1/machine.md#6-raw-pointer-access)を参照してください。

```ond title="main.ond"
package main

func readByte(address: u32) -> u8 {
    unsafe {
        var pointer: raw *u8 = address as raw *u8
        return *pointer
    }
}

func main() {
    _ = readByte(0x1000)
}
```

実行時には、`address`が対象機器の有効な`u8`領域を指すことを利用側で確認してください。\
`unsafe`は範囲、alignment、生存期間や権限を検証しません。\
rawポインタの比較演算は定義されません。
