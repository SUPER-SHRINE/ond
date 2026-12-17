# role

`role`文は、マニフェストで宣言した構成ごとに使うソース文を切り替えます。

## roleを選ぶ

`role`の後に構成名を書くと、その構成が選ばれたときに対応する文を使います。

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

roleを指定しない場合、どのroleにも属さない文が使われ、`mode`は`0`です。\
`Debug`を選ぶと`mode`は`1`、`Development`を選ぶと`2`になります。\
利用できるroleは`ond.toml`の`[roles]`に宣言します。

role構文の選択規則は[言語role仕様](../../../../specs/ond/language/v1/roles.md)、マニフェストと`--role`の選択は[project role仕様](../../../../specs/ond/build/roles.md)を参照してください。
