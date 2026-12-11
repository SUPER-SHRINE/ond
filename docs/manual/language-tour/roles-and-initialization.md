# roleと初期化

## role

`role`はmanifestで宣言した構成ごとに、選択するsource文を切り替えます。

```text
roles/
├─ ond.toml
└─ main.ond
```

```toml title="ond.toml"
[project]
name = "roles"
[roles]
names = ["Debug", "Development"]
[link]
startup = "external"
stack-size = 8192
output = ".ond/target/roles.bin"
[link.ram]
base = 4096
size = 65536
[link.exit]
mode = "loop"
```

```ond title="main.ond"
package main

func main() {
    var mode: u32 = 0

    role Debug {
        mode = 1
    }

    role Development {
        mode = 2
    }

    _ = mode
}
```

manifestに宣言したroleを選ぶと、そのroleに対応する文が使われます。\
共通文では`mode`は0、`Debug`では1、`Development`では2になります。

role構文の選択規則は[言語role仕様](../../../specs/ond/language/v1/roles.md)、manifestと`--role`は[project role仕様](../../../specs/ond/build/roles.md)を参照してください。

## global initialization

package-level `var`はzero value、またはcompile-time constant initializerで初期化します。

runtime function callはinitializerに使えません。

```ond title="main.ond"
package main

var initial:   u32 = 5
var zeroValue: u32

func main() {
    _ = initial + zeroValue
}
```

### zero value

初期化順は[実行仕様](../../../specs/ond/language/v1/execution.md#初期化とエントリ)を参照してください。

## main

実行projectのroot packageにはentry関数`main`を一つ宣言します。

```ond title="main.ond"
package main

func main() {
    var ready: bool = true
    _ = ready
}
```

### signature

`main`はparameterも戻り値も持ちません。

実行projectではこのsignatureの関数を一つ宣言します。

### entryの位置

library projectには`main`関数が必要ない場合があります。

entryと終了codeは[実行仕様](../../../specs/ond/language/v1/execution.md#初期化とエントリ)を参照してください。
