# for

初期化、条件、後処理を組み合わせた繰り返しや、コレクションの走査ができます。

## 繰り返す（for）

`for`には条件付き、3節、条件を省略する形があります。

```ond title="main.ond"
package main

func main() {
    var count: u32 = 0

    for count < 3 {
        count++
    }

    _ = count

    for i := 0; i < 10; i++ {
        _ = i
    }

    for i := 0; ; i++ {
        if i == 9 {
            break
        }
    }

    for {
    }
}
```

### スライスを順に読む

```ond
var values = []u32{3, 5, 8}
var index: u32
for index < len(values) {
    _ = values[index]
    index++
}
```

### 初期化、条件、後処理を使う

`for i := 0; i < 10; i++ {}`では`i := 0`を1回実行し、条件を評価してから本体を実行します。\
本体の後に`i++`を実行し、次の条件判定へ進みます。\
`continue`も後処理へ進みます。\
初期化で宣言した`i`は条件、後処理、本体で使え、繰り返しの外には残りません。

### 条件を省略する

`for i := 0; ; i++ {}`は条件を省略するため、`break`で抜けるまで繰り返します。

繰り返しの規則は[文仕様](../../../../specs/ond/language/v1/statements.md)、初期化で宣言した変数のスコープは[名前とscope仕様](../../../../specs/ond/language/v1/names-and-scopes.md)を参照してください。

### コレクションを反復する

配列とスライスでは要素、mapではキーを受け取ります。\
2個目の名前を指定すると、配列とスライスでは添え字、mapでは値を受け取ります。

```ond
for elem in slice {
    _ = elem
}

for elem, index in array {
    _ = elem
    _ = index
}

for key, value in records {
    _ = key
    _ = value
}

for _, value in records {
    _ = value
}
```

変数の束縛と実行時の動作は [for ... in の仕様](../../../../specs/ond/language/v1/statements.md#collection-iteration)を参照してください。
