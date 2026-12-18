# 識別子

識別子は、変数や関数などを指す名前です。\
先頭には英字や漢字などの文字（UnicodeのLetter）または`_`を使い、2文字目からは十進数字も使えます。

## 名前のスコープと表記

関数の外で宣言した`totalCount`は、同じパッケージ内のどのファイルからも参照できます。\
`main`の中で宣言した`localCount`は、その関数内だけで使える名前です。

```ond title="main.ond"
package main

var totalCount: u32 = 1
func main() {
    localCount := totalCount + 2
    _ = localCount
}
```

`_ = localCount`の`_`は、値を受け取って破棄するための空白識別子です。

大文字と小文字を区別するため、`totalCount`と`totalcount`は別の名前です。\
変数名には、予約語の`func`や組み込み名の`len`などは使えません。\
使える文字は[字句仕様](../../../../specs/ond/language/v1/lexical.md#source形式)、名前を宣言できる場所と参照できる範囲は[スコープの規則](../../../../specs/ond/language/v1/names-and-scopes.md#scopeとshadowing)を参照してください。
