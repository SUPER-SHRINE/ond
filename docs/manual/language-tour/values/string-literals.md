# 文字列リテラル

文字列リテラルの型は`string`です。文字列が保持するbyte列は変更不可で、長さや添字はbyte単位です。例えば`len("日本語")`の結果は`9`です。`s[lo:hi]`では両端の添字を指定し、元の文字列とstorageを共有する部分を得ます。

```ond
const Greeting = "hi" + "!"
var text = Greeting[0:2]
var first = text[0]
var same = text == "hi"
```

quoted literalは二重引用符で囲みます。`"a\x00\xff"`には`a`、NUL、`0xff`の3 byteが含まれます。raw literalはバッククォートで囲み、その中のバックスラッシュも入力したとおりのbyteになります。

byteを書き換えるには`text as []u8`でコピーします。`bytes as string`も現在のsliceから独立した文字列を作ります。

escapeは[字句仕様](../../../../specs/ond/language/v1/lexical.md#source形式)、文字列の操作は[文字列型](../../../../specs/ond/language/v1/types.md#文字列型)を参照してください。
