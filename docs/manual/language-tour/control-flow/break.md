# break

入れ子になった繰り返しでは、内側の一つから抜けます。

## 繰り返しを抜ける（break）

`break`は実行中の最も内側の繰り返しを終了します。

```ond title="main.ond"
package main

func main() {
    var count: u32 = 0

    for {
        if count == 3 {
            break
        }
        count++
    }

    _ = count
}
```

### 使える場所

`break`は繰り返しの中で使います。\
入れ子の繰り返しでは、最も内側の繰り返しから抜けます。

`break`を使える位置は[文仕様](../../../../specs/ond/language/v1/statements.md)を参照してください。
