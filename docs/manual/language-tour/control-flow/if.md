# if

条件式には`bool`を使い、条件の前に初期化文を置くこともできます。

## 条件で分ける（if）

条件が`true`のときにブロックを実行します。\
条件の前に初期化文を置き、その結果を判定できます。

```ond title="main.ond"
package main

func TrySomething() -> (u32, bool) {
    return 42, true
}

func main() {
    var count: u32 = 3
    if count > 0 {
        count++
    } else {
        count = 1
    }
    if value, ok := TrySomething(); ok == true {
        _ = value
    } else {
        _ = value
    }
    _ = count
}
```

### 条件とブロック

条件式は`bool`を返します。

### 初期化文で値を受け取る

`if value, ok := TrySomething(); ok == true {}`は初期化文で呼び出しの戻り値を受け取り、その後に`ok`を判定します。\
初期化文で宣言した`value`と`ok`はthenとelseの両ブロックから使え、`if`の外側には残りません。\
同じifの条件では条件の`ok == true`を`ok`だけにも書けます。

### else分岐

条件が`false`なら`else`のブロックを実行します。\
`else if`で条件を続けることもできます。

条件に応じて実行を停止する例は[trap](../builtins/trap.md)を参照してください。

条件式と初期化文は[文仕様](../../../../specs/ond/language/v1/statements.md)、変数のスコープは[名前とscope仕様](../../../../specs/ond/language/v1/names-and-scopes.md)を参照してください。
