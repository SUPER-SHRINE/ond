# インポート

インポートパスはプロジェクト名とサブパッケージのディレクトリから作ります。

## 別のパッケージを読み込む

`import`で別packageを参照します。\
インポートパスはプロジェクト名とサブパッケージのディレクトリから構成します。

```text
app/
├─ ond.toml
├─ main.ond
└─ math/
   └─ math.ond
```

```ond title="main.ond"
package main

import "app/math"

func main() {
    var result: u32 = math.Double(4)
    _ = result
}
```

```ond title="math/math.ond"
package math

func Double(value: u32) -> u32 {
    return value * 2
}
```

### パス依存ライブラリを読み込む

ライブラリプロジェクトのルートパッケージはプロジェクト名`mathlib`を宣言します。

実行プロジェクトのマニフェストでパス依存に登録するaliasはインポートパスに使わず、libraryのプロジェクト名をインポートします。\
実行プロジェクトのマニフェストでは登録名`calc`でpath依存を設定し、ソースではプロジェクト名`mathlib`をインポートします。

```text
projects/
├─ app/
│  ├─ ond.toml
│  └─ main.ond
└─ library/
   ├─ ond.toml
   └─ math.ond
```

```toml title="app/ond.toml"
[project]
name = "app"
[dependencies]
calc = { path = "../library" }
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

```ond title="app/main.ond"
package main

import "mathlib"

func main() {
    _ = mathlib.Add(20, 22)
}
```

```toml title="library/ond.toml"
[project]
name = "mathlib"
```

```ond title="library/math.ond"
package mathlib

func Add(left: u32, right: u32) -> u32 {
    return left + right
}
```

ライブラリのルートパッケージ、パス依存とインポートパスは[パッケージ仕様](../../../../specs/ond/build/packages.md#manifestとsource探索)および[名前解決仕様](../../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)を参照してください。

### importをまとめる

```ond
import (
    arithmetic "app/math"
    "mathlib"
)
```

各項目の構文とインポート名の規則は[名前解決仕様](../../../../specs/ond/language/v1/names-and-scopes.md#構文)を参照してください。
