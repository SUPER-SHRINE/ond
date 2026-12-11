# ソース

## コメント

`//`から行末まで、または`/*`から最初の`*/`までを書けます。

```ond title="main.ond"
// package宣言の前にもコメントを書けます
package main

func main() {
    /* 複数行に
       またがる説明 */
    var count: u32 = 3 // 行末にも書けます
    _ = count
}
```

### 行コメント

`//`以降は、その行の終わりまで字句として扱われません。

### ブロックコメント

`/*`と`*/`で囲みます。\
閉じる`*/`がないブロックコメントはエラーです。

コメントと字句の規則は[字句仕様](../../../specs/ond/language/v1/lexical.md#source形式)に定義されています。

## 識別子

識別子は変数や関数などを指す名前です。\
宣言した名前を同じpackage内で使います。

```ond title="main.ond"
package main

var totalCount: u32 = 1
func main() {
    localCount := totalCount + 2
    _ = localCount
}
```

### 名前を宣言する

名前の綴りは大文字小文字を区別します。

### 識別子として使える文字

識別子はUnicode文字または`_`で始まり、その後には数字も使えます。\
予約語や一部の組み込みbinding名は、通常の宣言名として使えません。\
どの名前を宣言できるかは[scope規則](../../../specs/ond/language/v1/names-and-scopes.md)を参照してください。

識別子の字句条件は[字句仕様](../../../specs/ond/language/v1/lexical.md#source形式)に定義されています。

## 改行

改行はトークンを区切り、文を終える位置では文末を作ります。\
式を続ける場合は、改行前を演算子など継続可能な位置にします。

```ond title="main.ond"
package main

func main() {
    var first:  u32 = 1
    var second: u32 = 2
    _ = first +
        second
}
```

### 文を終える改行

変数宣言の後の改行で文が終わります。\
文末記号の自動挿入条件は直前のtokenで決まります。

### 式を続ける改行

改行と文末挿入は[字句仕様](../../../specs/ond/language/v1/lexical.md#semicolonと改行)に定義されています。

## セミコロン

セミコロンは文を明示的に区切ります。\
改行やファイル末尾では、条件を満たすtokenの後に文末が自動挿入されます。

```ond title="main.ond"
package main

func main() {
    var first: u32 = 1; var second: u32 = 2
    _ = first + second
}
```

### 同じ行の文を分ける

同じ行に複数の文を書く場合は、`;`で区切れます。

### 改行で区切る

通常は一つの文を一行に書き、改行による文末挿入を使えます。\
`)`と`}`の直前ではセミコロンを省略できます。

文末挿入の条件は[字句仕様](../../../specs/ond/language/v1/lexical.md#semicolonと改行)に定義されています。
