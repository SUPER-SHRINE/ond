# パッケージ

同じdirectoryのsource fileは同じ`package`名を宣言します。\
`import` pathはproject名とsubpackage directoryから作り、別packageから直接参照するtop-level名やfield名はASCII大文字で始めます。

package path、scope、可視性の規則は[package仕様](../../../specs/ond/build/packages.md)と[名前解決仕様](../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)を参照してください。

## package

各source fileは先頭に`package`宣言を一つ持ちます。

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

### packageを宣言する

別packageから呼び出す`Add`は大文字で始まる公開名です。

projectのsource構成とimport pathは[package仕様](../../../specs/ond/build/packages.md)および[名前解決仕様](../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)に定義されています。

## import

`import`で別packageを参照します。\
import pathはproject名とsubpackage directoryから構成します。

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

### path依存のlibraryをimportする

library projectのroot packageはproject名`mathlib`を宣言します。

実行projectのmanifestでpath dependencyに登録するaliasはimport pathに使わず、libraryのproject名をimportします。
実行projectのmanifestでは登録名`calc`でpath依存を設定し、sourceではproject名`mathlib`をimportします。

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

library root package、path dependencyとimport pathは[package仕様](../../../specs/ond/build/packages.md#manifestとsource探索)および[名前解決仕様](../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)を参照してください。

### importをまとめる

```ond
import (
    arithmetic "app/math"
    "mathlib"
)
```

各entryの構文とimport名の規則は[名前解決仕様](../../../specs/ond/language/v1/names-and-scopes.md#構文)を参照してください。

## scope

package scopeでは同じpackage内の宣言を参照できます。\
内側blockの宣言は外側の同名宣言をshadowします。

scopeは宣言名を参照できる範囲です。

```ond title="main.ond"
package main

var value: u32 = 1

func main() {
    _ = value
    var value: u32 = 2
    {
        var value: u32 = 3
        _ = value
    }
    _ = value
}
```

scope規則は[名前とscope仕様](../../../specs/ond/language/v1/names-and-scopes.md#scopeとshadowing)を参照してください。

## 公開範囲

package外から直接参照するtop-level宣言名とstruct field名はASCII大文字で始めます。

```text
app/
├─ ond.toml
├─ main.ond
└─ profile/
   └─ profile.ond
```

```ond title="profile/profile.ond"
package profile

type Profile struct {
    Name: string
    age:  u32
}

func NewProfile() -> Profile {
    return Profile{Name: "Aki"}
}
```

```ond title="main.ond"
package main

import "app/profile"

func main() {
    var record: profile.Profile = profile.NewProfile()
    _ = record.Name[0]
}
```

### struct field

可視性規則は[名前とscope仕様](../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)と[型仕様](../../../specs/ond/language/v1/types.md#型同一性)を参照してください。
