# 論理演算子

`!`は一つの`bool` operandを受け取り、`bool`を返します。\
`&&`と`||`は二つの`bool` operandを受け取り、左辺から評価して短絡します。\
右辺も名前解決と型検査の対象です。

評価順と短絡条件は[式仕様](../../../../specs/ond/language/v1/expressions.md#式と評価順)を参照してください。

## 論理否定(NOT) `!`

`!`は一つの`bool`値を反転します。

```ond title="main.ond"
package main

func main() {
    var locked:   bool = false
    var unlocked: bool = !locked
    _ = unlocked
}
```

## 論理積(AND) `&&`

`&&`は二つの`bool`値の論理積を求めます。\
左辺がfalseなら右辺の値評価を省略します。

```ond title="main.ond"
package main

func main() {
    var hasFile: bool = true
    var isOpen:  bool = true
    var canRead: bool = hasFile && isOpen
    _ = canRead
}
```

## 論理和(OR) `||`

`||`は二つの`bool`値の論理和を求めます。\
左辺がtrueなら右辺の値評価を省略します。

```ond title="main.ond"
package main

func main() {
    var isAdmin:  bool = false
    var ownsItem: bool = true
    var allowed:  bool = isAdmin || ownsItem
    _ = allowed
}
```
