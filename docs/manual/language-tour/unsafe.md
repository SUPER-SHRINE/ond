# unsafeと低水準操作

## raw pointer

通常のOnd storageにはmanaged reference `*T`を使います。\
`raw *T`は型`T`の値へアクセスするbus addressを保持し、参照先の有効範囲や生存期間を管理しません。

`raw *T`の宣言や受け渡しは`unsafe`の外でもできます。\
address変換、参照外し、index読書きには`unsafe` blockが必要です。\
これらの操作条件は[型仕様](../../../specs/ond/language/v1/static-checking.md#型)、targetが定めるaddress・alignment・アクセス範囲は[Kagura machine仕様](../../../specs/ond/targets/kagura-v1/machine.md#6-raw-pointer-access)を参照してください。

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
raw pointerの比較演算は定義されません。

## asm（Kagura v1）

`asm`はKagura v1向けの命令列を記述し、registerとOnd値の間で値を受け渡します。\
`unsafe` block内でのみ記述できます。

```ond title="main.ond"
package main

func main() {
    unsafe {
        var input: u32 = 41
        asm (r1 <- input) {
            ADD r1, r1, r0, 1
        }
        _ = input

        var output: u32 = 0
        asm (r1 -> output) {
            ADD r1, r0, r0, 42
        }
        _ = output

        var value: u32 = 41
        asm (r1 <-> value) {
            ADD r1, r1, r0, 1
        }
        _ = value

        var entry: u32 = 0x1000
        asm noreturn (r1 <- entry) {
            JZ r0, r0, r1, 0
        }
    }
}
```

### 入力binding

`r1 <- input`は開始前の`input`をregisterへ読み込みます。\
命令本文で`r1`を書き換えても、入力だけのbindingでは`input`へ書き戻しません。

### 出力binding

`r1 -> output`は正常継続時にregisterの値を`output`へ書き込みます。

### 双方向binding

`r1 <-> value`は実行前の`value`をregisterへ読み込み、正常継続時に値を書き戻します。

### `asm noreturn`で外部へ移る

`asm noreturn`は直後のOnd codeへ継続しないことを表します。

この例を実行するには、移行先のcodeを`0x1000`へ配置し、そのentryが必要とするstackや引数を用意しておきます。\
この配置や準備は通常のlink配置では自動的に保証されません。\
`asm noreturn`では`defer`が実行されないため、必要なcleanupは移行前に済ませます。

### targetと命令構文

命令本文はKagura v1固有です。

変数をレジスターへ直接渡せるのは、[Kagura ABIの`Direct-1`分類](../../../specs/ond/targets/kagura-v1/abi.md#3-value-classification)に該当する型です。\
`u64`や`f64`の値を命令列で読み書きする場合は、その値を指すポインターを渡してください。

bindingは[inline assembly仕様](../../../specs/ond/language/v1/inline-assembly.md)、命令形式は[Kagura v1仕様](../../../specs/ond/targets/kagura-v1/inline-assembly.md)を参照してください。
