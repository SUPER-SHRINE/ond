# 関数

関数signatureはparameter型の列と、必要なら戻り値型の列で構成します。\
関数呼出しはsignatureに合う引数を渡し、methodではreceiverを別に指定します。

宣言、呼出し、戻り値、methodの条件は[宣言仕様](../../../specs/ond/language/v1/declarations.md#関数)と[型仕様](../../../specs/ond/language/v1/types.md#method)に定められています。

## 関数宣言

`func`で関数を宣言します。\
parameterには名前と型を書き、必要なら戻り値の型を指定します。

```ond title="main.ond"
package main

func add(left: u32, right: u32) -> u32 {
    return left + right
}

func main() {
    var total: u32 = add(3, 4)
    _ = total
}
```

### 関数本体

関数本体はblockです。\
各経路は値を返すか、`trap`などで正常終端以外に到達しなければなりません。

宣言規則は[宣言仕様](../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

## 関数呼び出し

関数名の後ろに括弧でargumentを並べて呼び出します。

引数は左から順に評価します。

```ond title="main.ond"
package main

func multiply(value: u32, factor: u32) -> u32 {
    return value * factor
}

func main() {
    var result: u32 = multiply(6, 7)
    _ = result
}
```

### argumentを渡す

固定のparameterごとに、対応する型のargumentを一つ渡します。

### 結果を受け取る

戻り値のない関数も呼び出せます。

### 可変長parameter

parameter列の末尾に`values: ...u32`と書くと、`u32`の値を任意の個数で受け取れます。\
関数内で`values`を使うときの型は`[]u32`です。

```ond
package main

func count(base: u32, values: ...u32) -> u32 {
    return base + len(values)
}

func main() {
    var inputs = []u32{10, 20, 30}
    var call: func(u32, ...u32) -> u32 = count
    _ = call(5)            // 5
    _ = call(5, 10, 20)    // 7
    _ = call(5, inputs...) // 8
}
```

`inputs...`を使う呼出しでは、関数内での要素の変更が元のsliceからも見えます。\
要素を個別に並べた呼出しでは、それらの値を格納する新しいsliceが作られます。\
`func(u32, ...u32) -> u32`と`func(u32, []u32) -> u32`は異なる関数型です。

callとsignatureは[宣言仕様](../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

## return

`return`は関数の実行を終え、宣言された戻り値を呼び出し元へ返します。

```ond title="main.ond"
package main

func double(value: u32) -> u32 {
    return value * 2
}

func main() {
    var result: u32 = double(5)
    _ = result
}
```

### 値を返す

returnする値の型は関数宣言の戻り値型に一致させます。

### 戻り値のない関数

戻り値の型を省略した関数は値を返しません。\
returnで値を返す場合は、関数signatureに戻り値型が必要です。

return規則は[宣言仕様](../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

## 複数戻り値

関数は固定個数の値を複数返せます。\
戻り値型を括弧内に列挙します。

```ond title="main.ond"
package main

func bounds(value: u32) -> (u32, u32) {
    return 0, value
}

func main() {
    low, high := bounds(8)
    _ = low
    _ = high
}
```

### 値を並べて返す

returnする値の数と型は宣言と対応します。

### call結果を受け取る

複数戻り値のcallは、同数の左辺へ展開できます。

複数戻り値の規則は[宣言仕様](../../../specs/ond/language/v1/declarations.md#関数)を参照してください。

## 関数型

関数型はparameterと戻り値の型でsignatureを表します。\
`type`で名前を付けられます。

```ond title="main.ond"
package main

func main() {
    var handler: func(u32) -> u32 = double
    _ = handler
}

func double(value: u32) -> u32 {
    return value * 2
}
```

### signatureを定義する

`func(u32) -> u32`は`u32`を一つ受け取り、`u32`を返す関数型です。\
parameter名は説明用に省略できます。

### 関数値との適合

名前付き型の定義については[型定義](declarations.md#型定義)を参照してください。

[可変長parameterを持つ関数型](functions.md#可変長parameter)では、末尾のparameter型を`...T`と書きます。

関数型の規則は[型仕様](../../../specs/ond/language/v1/types.md#型同一性)を参照してください。

## 関数値とラムダ

トップレベルの関数や関数リテラルは、変数に格納したり、引数や戻り値として渡したりできます。

```ond
package main

func offsetBy(value: u32) -> func(u32) -> u32 {
    return func(x: u32) -> u32 { return x + value }
}

func main() {
    var addTwo    = offsetBy(2)
    var result    = addTwo(3)
    var immediate = func(x: u32) -> u32 { return x * 2 }(result)

    if immediate != 10 { trap "unexpected result" }
}
```

関数リテラルは、作成した時点で外側の局所変数の値をコピーします。\
そのコピーは読み取り専用です。\
外側の変数を共有するには、外側で`p := &x`とし、関数リテラルから`*p`を読み書きします。

関数型のzero valueは`nil`です。\
`f == nil`または`f != nil`で調べられます。\
captureと呼出しの詳細は[関数リテラル](../../../specs/ond/language/v1/expressions.md#関数リテラル)を参照してください。

## メソッド

メソッドはreceiverを持つ関数です。\
名前付き型に対して宣言します。

```ond title="main.ond"
package main

type Counter struct {
    value: u32
}

func (counter: *Counter) Increment() {
    counter.value++
}

func (counter: Counter) Value() -> u32 {
    return counter.value
}

func main() {
    var counter: Counter = Counter{value: 4}
    counter.Increment()
    _ = counter.Value()
}
```

### receiverを書く

`func (counter: *Counter) Increment()`はpointer receiverです。\
method内で元の値のfieldを更新できます。

### methodを呼ぶ

value receiverの`Value`は値を読み取り、`u32`を返します。

### interface経由で呼ぶ

interfaceの構成、変換と呼出しは[interface](interface.md)の例を参照してください。

receiver条件は[型仕様](../../../specs/ond/language/v1/types.md#method)を参照してください。
