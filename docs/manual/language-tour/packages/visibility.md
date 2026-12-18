# 公開範囲

別パッケージから直接参照するには、宣言名や構造体のフィールド名が公開名である必要があります。

## 別パッケージへ名前を公開する

パッケージ外から直接参照するトップレベルの宣言名と構造体のフィールド名はASCII大文字で始めます。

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

### 構造体のフィールド

可視性規則は[名前とscope仕様](../../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)と[型仕様](../../../../specs/ond/language/v1/types.md#型同一性)を参照してください。
