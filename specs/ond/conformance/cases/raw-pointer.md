# Raw pointer適合case
<!-- ond-spec-id: conformance/cases/raw-pointer -->

## Kagura scalar accessとaddress wrap
<!-- ond-spec-id: conformance/raw-pointer/scalar-access-wrap -->

要件は`PTR-02`と`MEM-04`、適用版はOnd Language v1とKagura v1とする。次の完全な`main.ond`をCore検査後にKagura実行する。deviceは`0x20000000`から64 byteの読み書きを受け付け、初期値をoffset 0のu8=11、offset 2のu16=1234、offset 4のu8=22とし、その他のbyteを`0xcc`とする。各accessの方向、device内offset、幅をsource順で記録する。

```ond
package main
func echo(p: raw *u32) -> raw *u32 { return p }
func main() {
    unsafe {
        var bytes = 0x20000000 as raw *u8
        var halves = 0x20000000 as raw *u16
        var words = echo(0xfffffffc as raw *u32)
        var wrap: u32 = 0x48000001
        var first = *bytes
        var second = halves[1]
        words[wrap] = first as u32 + second as u32
        bytes[4] = words[wrap] as u8
        bytes[4] += 1
        words[wrap + 2] = words as u32
    }
}
```

期待結果はCore accept、正常終了、access trace `[(read,0,1),(read,2,2),(write,0,4),(read,0,4),(write,4,1),(read,4,1),(write,4,1),(write,8,4)]`、終了後のoffset 0 u32=`1245`、offset 4 u8=`222`、offset 8 u32=`0xfffffffc`とする。期待traceは[Kagura raw pointer access](../../targets/kagura-v1/machine.md#6-raw-pointer-access)の型幅とu32 address wrap、およびruntimeの代入順から導く。
