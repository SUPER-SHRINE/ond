# defer

`defer f(args)`は、現在の関数が正常に戻るときに行うcallを登録します。calleeと引数は`defer`に到達した時点で評価します。登録したcallは、戻り値を評価した後で登録と逆順に呼ばれます。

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

loopの同じ文に繰り返し到達した場合も、そのたびに登録が増えます。methodや関数リテラルのcallも登録できます。実行条件は[defer仕様](../../../../specs/ond/language/v1/statements.md#defer)を参照してください。
