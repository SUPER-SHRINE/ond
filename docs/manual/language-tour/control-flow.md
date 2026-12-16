# 制御フロー

## if

`if`は条件がtrueのときにblockを実行します。\
条件の前にinit文を置き、その結果を判定できます。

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

### 条件とblock

条件式は`bool`を返します。

### init文で値を受け取る

`if value, ok := TrySomething(); ok == true {}`はinit文でcallの戻り値を受け取り、その後に`ok`を判定します。\
init文で宣言した`value`と`ok`はthenとelseの両blockから使え、`if`の外側には残りません。\
同じif headerでは条件の`ok == true`を`ok`だけにも書けます。

### else分岐

条件がfalseなら`else`のblockを実行します。\
`else if`で条件を続けることもできます。

条件式とinit文は[文仕様](../../../specs/ond/language/v1/statements.md)、変数のscopeは[名前とscope仕様](../../../specs/ond/language/v1/names-and-scopes.md)を参照してください。

## switch

`switch`は式の値に応じて`case`を選びます。\
一つの`case`で複数の定数値を扱うときは、値をコンマで区切ってください。

```ond title="main.ond"
package main

func score(level: u32) -> u32 {
    var points: u32 = 0

    switch level {
    case 1, 2:
        points = 10
        fallthrough
    case 3:
        points += 5
    default:
        points = 1
    }

    return points
}

func main() {
    _ = score(2) // 15
    _ = score(3) // 5
    _ = score(9) // 1
}
```

`case`の条件と制御の流れは[文仕様](../../../specs/ond/language/v1/statements.md#switch)を参照してください。

## for

`for`には条件付き、3 clause、条件を省略する形があります。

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

### Sliceを順に読む

```ond
var values = []u32{3, 5, 8}
var index: u32
for index < len(values) {
    _ = values[index]
    index++
}
```

### init、条件、postを使う

`for i := 0; i < 10; i++ {}`では`i := 0`を1回実行し、条件を評価してからbodyを実行します。\
bodyの後に`i++`を実行し、次の条件判定へ進みます。\
`continue`もpostへ進みます。\
initで宣言した`i`は条件、post、bodyで使え、loopの外には残りません。

### 条件を省略する

`for i := 0; ; i++ {}`は条件を省略するため、`break`で抜けるまで繰り返します。

loopの規則は[文仕様](../../../specs/ond/language/v1/statements.md)、initで宣言した変数のscopeは[名前とscope仕様](../../../specs/ond/language/v1/names-and-scopes.md)を参照してください。

## break

`break`は実行中の最も内側のloopを終了します。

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

### 適用できる位置

`break`はloop内で使います。\
nested loopでは最も内側のloopから抜けます。

breakの位置条件は[文仕様](../../../specs/ond/language/v1/statements.md)を参照してください。

## continue

`continue`は現在のloop反復の残りを飛ばし、次の反復へ進みます。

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

### 適用できる位置 {#適用できる位置-continue}

`continue`はloop内で使い、loop自体は終了しません。\
loop条件は次の反復で改めて評価されます。

continueの位置条件は[文仕様](../../../specs/ond/language/v1/statements.md)を参照してください。

### コレクションの反復

配列とスライスでは要素、map ではキーを受け取ります。2 個目の名前を指定すると、配列とスライスでは添え字、map では値を受け取ります。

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

束縛と実行時動作は [for ... in の仕様](../../../specs/ond/language/v1/statements.md#collection-iteration)を参照してください。

## defer

`defer f(args)`は、現在の関数が正常に戻るときに行うcallを登録します。\
calleeと引数は`defer`に到達した時点で評価します。\
登録したcallは、戻り値を評価した後で登録と逆順に呼ばれます。

```ond
package main

var total: u32

func add(value: u32) { total = total * 10 + value }

func run() {
    var i: u32

    for i = 1; i <= 3; i++ {
        defer add(i)
    }
}

func main() {
    run()
    if total != 321 { trap "unexpected order" }
}
```

loopの同じ文に繰り返し到達した場合も、そのたびに登録が増えます。\
methodや関数リテラルのcallも登録できます。\
実行条件は[defer仕様](../../../specs/ond/language/v1/statements.md#defer)を参照してください。

## trap

`trap`は理由を指定して、実行時faultを発生させる文です。

```ond title="main.ond"
package main

func main() {
    var count: u32 = 0

    if count == 0 {
        trap "count must be nonzero"
    }
}
```

### 理由を付ける

`trap`の後ろに文字列リテラルを置き、faultの理由を示します。

trapの条件と理由は[組み込み仕様](../../../specs/ond/language/v1/builtins.md#8-trap)を参照してください。
