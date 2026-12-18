# 文の区切り

通常は1行に1文ずつ書きます。\
改行やファイルの末尾でセミコロンが自動的に入るかどうかは、直前のトークンで決まります。

## 改行で文を終え、式を続ける

この例では、`1`と`2`の後の改行でそれぞれの変数宣言が終わります。\
`first +`の後ではセミコロンが入らないため、次の行の`second`までが一つの式です。

```ond title="main.ond"
package main

func main() {
    var first:  u32 = 1
    var second: u32 = 2
    _ = first +
        second
}
```

## セミコロンで文を分ける

同じ行に複数の文を書く場合は、`;`で区切ります。

```ond title="main.ond"
package main

func main() {
    var first: u32 = 1; var second: u32 = 2
    _ = first + second
}
```

閉じ括弧`)`や`}`の直前では、セミコロンを省略できます。\
改行と自動挿入の条件は[字句仕様](../../../../specs/ond/language/v1/lexical.md#semicolonと改行)で定義されています。
