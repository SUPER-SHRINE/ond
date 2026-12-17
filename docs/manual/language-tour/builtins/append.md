# append

`append`はスライスの末尾に要素を追加し、追加後のスライスを返します。\
容量を超えると新しい領域を確保します。\
長さが変わるため、返されたスライスを受け取ります。

## 個別の値と別のスライスを追加する

```ond title="main.ond"
package main

func main() {
    values := []u32{3, 5}
    values = append(values, 8, 13)
    extra := []u32{21}
    values = append(values, extra...)
    _ = values[4]
}
```

個別の値は`append(values, 8, 13)`のように並べます。\
別のスライスの要素を追加するときは、`append(values, extra...)`のように展開します。\
一回の呼び出しでは、個別の値かスライス展開のどちらかを使います。

スライスの型と共有の例は[スライス](../types/slices.md)、作成は[make](make.md)を参照してください。\
戻り値と容量を超えた場合の動作は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#52-append)で定義されています。
