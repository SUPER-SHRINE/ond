# defer

登録した呼び出しは、関数が戻るときに引数評価後の状態で逆順に実行されます。

## 関数終了時に呼び出す（defer）

`defer f(args)`は、現在の関数が正常に戻るときに行う呼び出しを登録します。\
呼び出す関数と引数は、`defer`に到達した時点で評価します。\
正常終了時には、登録した呼び出しが登録と逆順に一度ずつ実行されます。\
戻り値が確定する順序は[返却仕様](../../../../specs/ond/language/v1/statements.md#return)を参照してください。

```ond title="main.ond"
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

繰り返しの同じ文に繰り返し到達した場合も、そのたびに登録が増えます。\
メソッドや関数リテラルの呼び出しも登録できます。\
実行条件は[defer仕様](../../../../specs/ond/language/v1/statements.md#defer)を参照してください。
