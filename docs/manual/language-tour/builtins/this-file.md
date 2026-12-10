# thisFile

`thisFile()`は、呼出しを書いたsource fileの論理pathを`string`で返します。

```ond
func main() {
    var sourcePath: string = thisFile()
    var firstByte: u8 = sourcePath[0]
}
```

例えばproject直下の`main.ond`で呼ぶと`"main.ond"`を返します。subpackageのpathには区切りとして`/`を使います。

pathの決定規則は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#6-thisfile)を参照してください。
