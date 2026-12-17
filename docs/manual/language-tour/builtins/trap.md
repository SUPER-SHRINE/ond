# trap

`trap`文は、理由を指定して実行時に停止します。

## 実行を停止する（trap）

この例では、`count`が`0`のときに実行を停止します。

```ond title="main.ond"
package main

func main() {
    var count: u32 = 0

    if count == 0 {
        trap "count must be nonzero"
    }
}
```

### 理由を付ける

`trap`の後ろに文字列リテラルを置き、停止理由を示します。

条件分岐の書き方は[if](../control-flow/if.md)を参照してください。\
停止条件と理由は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#8-trap)で定義されています。
