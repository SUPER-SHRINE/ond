# 真偽値（bool）

| 型 | 取り得る値 |
| --- | --- |
| `bool` | `true`（真）、`false`（偽） |

## 条件を組み合わせる

`ready`が`true`で`finished`が`false`なので、例の`canStart`は`true`になります。

```ond title="main.ond"
package main

func main() {
    var ready:    bool = true
    var finished: bool = false
    var canStart: bool = ready && !finished

    _ = canStart
}
```

`!`は真偽値を反転し、`&&`は両方が真のときに真になります。\
論理演算子の評価順と短絡動作は[論理演算子](../../operators/logical-operators.md)、式の型条件は[静的成立条件](../../../../../specs/ond/language/v1/static-checking.md#式の型条件)を参照してください。
