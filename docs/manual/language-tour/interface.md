# interface

## interface

interfaceには呼び出し側から利用できるmethod要件を記述します。\
method名はASCII大文字で始めます。\
構成するinterfaceのmethod要件は合成され、同名・同signatureの要件は一つにまとまります。

次の例では`Reader`を`Stepper`に構成し、`Counter`の公開methodを通じて値を読み書きします。\
`Counter`の値を`Reader`へ変換すると値がcopyされ、`*Counter`を`Stepper`へ変換すると元のstorageを共有します。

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

interfaceへの変換では、変換元のmethod集合に各要件と同名でsignatureが一致する公開methodが必要です。\
interfaceのmethod集合、変換とdispatchの条件は[型仕様](../../../specs/ond/language/v1/types.md#interface)を参照してください。

receiver条件は[methodの説明](functions.md#メソッド)を参照してください。
