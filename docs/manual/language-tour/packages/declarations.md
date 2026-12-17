# パッケージ宣言

同じディレクトリにあるソースファイルは、同じパッケージ名を宣言します。

## パッケージを宣言する

各ソースファイルは先頭に`package`宣言を一つ持ちます。

```text
app/
├─ ond.toml
├─ main.ond
├─ helper.ond
└─ math/
   └─ add.ond
```

```toml title="ond.toml"
[project]
name = "app"
[link]
startup = "external"
stack-size = 8192
output = ".ond/target/app.bin"
[link.ram]
base = 4096
size = 65536
[link.exit]
mode = "loop"
```

```ond title="main.ond"
package main

import "app/math"
func main() {
    _ = helper()
    _ = math.Add(20, 22)
}
```

```ond title="helper.ond"
package main

func helper() -> u32 {
    return 1
}
```

```ond title="math/add.ond"
package math

func Add(left: u32, right: u32) -> u32 {
    return left + right
}
```

### パッケージ名を宣言する

別パッケージから呼び出す`Add`は大文字で始まる公開名です。

プロジェクトのソース構成とインポートパスは[パッケージ仕様](../../../../specs/ond/build/packages.md)および[名前解決仕様](../../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)に定義されています。
