# 可変長引数

引数列の末尾に`...T`を書くと、同じ型の値を任意の個数で受け取れます。

## 可変長引数を受け取る

引数列の末尾に`values: ...u32`と書くと、`u32`の値を任意の個数で受け取れます。\
関数内で`values`を使うときの型は`[]u32`です。

```ond title="main.ond"
package main

func count(base: u32, values: ...u32) -> u32 {
    return base + len(values)
}

func main() {
    var inputs = []u32{10, 20, 30}
    var call: func(u32, ...u32) -> u32 = count
    _ = call(5)            // 5
    _ = call(5, 10, 20)    // 7
    _ = call(5, inputs...) // 8
}
```

`inputs...`を使う呼び出しでは、関数内での要素の変更が元のスライスからも見えます。\
要素を個別に並べた呼び出しでは、それらの値を格納する新しいスライスが作られます。\
`func(u32, ...u32) -> u32`と`func(u32, []u32) -> u32`は異なる関数型です。

呼び出しとシグネチャは[宣言仕様](../../../../specs/ond/language/v1/declarations.md#関数)を参照してください。
