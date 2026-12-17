# インターフェース

インターフェース型には、利用側が呼び出せるメソッドの要件を記述します。\
メソッド名はASCII大文字で始めます。

## メソッド要件を定義して組み合わせる

次の例では、`Reader`の要件を`Stepper`に合成し、`Counter`のメソッドを通じて値を読み書きします。\
同名でシグネチャが一致する要件を複数の経路から合成した場合、要件は1つにまとまります。

```ond title="main.ond"
package main

type Counter struct { value: u32 }

func (counter: Counter) Read() -> u32 {
    return counter.value
}

func (counter: *Counter) Step() {
    counter.value++
}

type Reader interface { Read() -> u32 }

type Stepper interface { Reader; Step() }

func main() {
    var counter:  Counter = Counter{value: 4}
    var snapshot: Reader  = counter as Reader
    var live:     Stepper = (&counter) as Stepper

    live.Step()

    var current: Reader = live as Reader
    _ = snapshot.Read()
    _ = current.Read()
}
```

インターフェースへの変換では、変換元の公開メソッドの中に各要件と名前・シグネチャが一致するメソッドが必要です。\
`snapshot`は変換時点の`counter`のコピーを保持するため、`snapshot.Read()`は`4`を返します。\
`live`は`&counter`を通じて元の変数を共有するので、`live.Step()`の後は`current.Read()`で`5`が得られます。

## 無名インターフェース型を使う

メソッド要件を型注釈に直接書くと、名前を付けずにインターフェース型を使えます。

```ond title="main.ond"
package main

type Counter struct { value: u32 }

func (counter: Counter) Read() -> u32 {
    return counter.value
}

func main() {
    var c: Counter = Counter{value: 4}
    r := c as interface { Read() -> u32 }
    _ = r.Read()
}
```

`r := c as interface { Read() -> u32 }`では、`as`の後ろに書いた形が変換先の無名インターフェース型です。\
`var r: interface { Read() -> u32 }`のように初期値を省略したとき、`r`の初期値は`nil`です。

型の同一性と変換の条件は[型仕様](../../../../specs/ond/language/v1/types.md#interface)、レシーバーの条件は[メソッドを宣言して呼び出す](../functions/methods.md#メソッドを宣言して呼び出す)を参照してください。
