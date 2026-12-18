# continue

`continue`は現在の反復の残りを飛ばします。

## 残りの処理を飛ばす

次の反復へ進みます。3節の`for`では、次の条件判定の前に後処理を実行します。

```ond title="main.ond"
package main

func main() {

    var count: u32 = 0

    for count < 4 {
        count++
        if count == 2 {
            continue
        }

        _ = count
    }
}
```

### 使える場所 {#適用できる位置-continue}

`continue`は繰り返しの中で使います。\
次の反復では条件を改めて評価します。

`continue`を使える位置は[文仕様](../../../../specs/ond/language/v1/statements.md)を参照してください。
