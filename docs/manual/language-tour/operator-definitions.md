# operator定義

custom operatorは同じpackageで定義する名前付き型の構文です。\
operand数とkindで候補を選び、適合する定義がなければunderlying typeの組み込み演算を使います。\
単項と二項は別kindで、`[]`と`[]=`も区別します。

宣言signatureと解決条件は[operator仕様](../../../specs/ond/language/v1/expressions.md#user-defined-operator)を参照してください。

## 算術operator定義

```ond title="main.ond"
package main

type Count struct { value: i32 }

operator (left: Count) +(right: Count) -> Count {
    return Count{value: left.value + right.value}
}

func main() {
    var sum: Count = Count{value: 20} + Count{value: 22}
    _ = sum.value
}
```

### operatorを宣言する

operatorの宣言はreceiver型と同じpackageに置きます。

## index getter `[]`

`operator ... [](operator-definitions/index)`は名前付き型にindex読み取り構文を定義します。

```ond title="main.ond"
package main

type List struct { values: [2]i32 }

operator (list: List) [] (index: u32) -> i32 {
    return list.values[index]
}

func main() {
    var list:  List = List{values: [2]i32{20, 22}}
    var value: i32  = list[1]
    _ = value
}
```

### getterを定義する

operatorはindexを受け取り、`i32`値を返します。

### index構文で読む

custom getter一般にbuiltin配列と同じbounds保証があるという意味ではありません。

## index setter `[]=`

`operator ... []=(index, value)`は名前付き型にindex代入構文を定義します。

```ond title="main.ond"
package main

type List struct { values: [2]i32 }

operator (list: *List) []= (index: u32, value: i32) {
    list.values[index] = value
}

func main() {
    var list: List = List{values: [2]i32{20, 22}}
    list[1] = 42
    _ = list.values[1]
}
```

## len operator定義

`operator (receiver) len() -> u32`で名前付き型への`len(value)`を定義できます。

```ond title="main.ond"
package main

type List struct { values: [2]i32 }

operator (list: List) len () -> u32 {
    return len(list.values)
}

func main() {
    var list: List = List{values: [2]i32{20, 22}}
    var size: u32  = len(list)
    _ = size
}
```

### builtin lenとの違い

名前付き型に適合するcustom operatorが先に選ばれます。\
custom `len`は通常callとして扱われ、builtin配列`len`のconstant性とは異なります。
