# 文字列（string）

| 型 | 各バイトの値（`u8`） | 長さの表現範囲（`u32`） | ゼロ値 |
| --- | ---: | ---: | --- |
| `string` | 0〜255 | 0〜4,294,967,295バイト | `""`（空文字列） |

表の長さの範囲は、[文字列の`len`](../../../../../specs/ond/language/v1/builtins.md#43-文字列に対するlen)が返す`u32`の範囲です。\
実際に確保できる長さは利用可能なメモリに依存します。

`len("日本語")`は`9`を返します。\
文字列リテラルの長さはコンパイル時定数で、ここでは3文字をUTF-8の9バイトとして数えます。\
ほかの例は[len](../../builtins/len.md)を参照してください。

二重引用符で囲む文字列ではエスケープを使え、バッククォートで囲むraw文字列ではバックスラッシュもそのままのバイトになります。

## 文字列を書く

通常の文字列では、たとえば`\x00`と`\xff`がそれぞれNULバイトと`0xff`バイトになります。\
`escaped`に入るのは、`a`、NUL、`0xff`の3バイトです。\
`raw`には`a`、バックスラッシュ、`n`が順に並びます。

```ond title="main.ond"
package main

func main() {
    var greeting: string = "hi!"
    var escaped:  string = "a\x00\xff"
    var raw:      string = `a\n`

    _ = greeting == "hi!"
    _ = escaped[0]
    _ = raw[1]
}
```

エスケープの種類と文字列リテラルのデコードは[字句仕様](../../../../../specs/ond/language/v1/lexical.md#source形式)を参照してください。

## 連結・添字・部分文字列

`+`でバイト列を連結し、`s[i]`で1バイトを読み取れます。\
`s[lo:hi]`では開始位置`lo`と終了位置`hi`の両方を指定し、元の文字列と記憶領域を共有する部分文字列を得ます。\
長さと添字の単位はバイトです。\
文字列が保持するバイト列は変更できません。

```ond title="main.ond"
package main

func main() {
    var text:  string = "hi" + "!"
    var first: u8     = text[0]
    var part:  string = text[0:2]

    _ = first
    _ = part == "hi"
}
```

例では`text`が`"hi!"`、`first`が`h`のバイト値104、`part`が`"hi"`です。\
そのため`part == "hi"`は`true`になります。\
バイト列の比較と部分文字列の範囲は[文字列型](../../../../../specs/ond/language/v1/types.md#文字列型)を参照してください。
