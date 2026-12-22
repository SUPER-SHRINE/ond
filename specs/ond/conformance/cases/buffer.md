# Buffer
<!-- ond-spec-id: conformance/cases/buffer -->

要件は`BUF-01`とし、[Buffer操作](../../language/v1/builtins.md#buffer操作)、[メモリ管理](../../language/v1/execution.md#メモリ管理)、[代入評価](../../language/v1/runtime-behavior.md#代入評価)および[Kaguraのfault](../../targets/kagura-v1/machine.md#faultと観測結果)を適用する。\
版、sourceとmanifestの復元、Coreの診断の比較は[共通前提](./README.md#入力と期待結果の読み方)に従う。

## 静的検査
<!-- ond-spec-id: conformance/cases/buffer-static -->

各行で`package main`、`func main() { 文 }`をLF区切り・末尾LFありで`main.ond`に置く。\
`BUF-01.named-raw-destination`は`package main`の直後に`type Addr raw *u8`を1行加える。\
操作はCore検査とし、不成立時には該当する束縛、式または型の位置に対応する診断を確認する。

| Case ID | 文 | 期待 |
| --- | --- | --- |
| BUF-01.binding-buffer | `var buffer:u32; _ = buffer` | 拒否。組み込み型名を束縛に使用 |
| BUF-01.binding-alloc | `var alloc:u32; _ = alloc` | 拒否。組み込み名を束縛に使用 |
| BUF-01.binding-free | `var free:u32; _ = free` | 拒否。組み込み名を束縛に使用 |
| BUF-01.alloc-arity | `_ = alloc()` | 拒否。個数が不一致 |
| BUF-01.free-arity | `free()` | 拒否。個数が不一致 |
| BUF-01.alloc-type | `var n:i32; _ = alloc(n)` | 拒否。引数は`u32`を要求 |
| BUF-01.free-type | `var n:u32; free(n)` | 拒否。引数は`buffer`を要求 |
| BUF-01.free-result | `_ = free(alloc(1))` | 拒否。結果を要求する式 |
| BUF-01.nil | `var b:buffer = nil; _ = b` | 拒否。nilを表せる型ではない |
| BUF-01.compare | `var b:buffer; _ = b == b` | 拒否。組み込み比較の型条件を満たさない |
| BUF-01.map-key | `var values:map[buffer]u32; _ = values` | 拒否。key型条件を満たさない |
| BUF-01.index-type | `var b:buffer; var i:i32; _ = b[i]` | 拒否。indexは`u32`を要求 |
| BUF-01.address-byte | `var b:buffer; _ = &b[0]` | 拒否。要素の参照取得 |
| BUF-01.cap | `var b:buffer; _ = cap(b)` | 拒否。slice型を要求 |
| BUF-01.append | `var b:buffer; _ = append(b, 1)` | 拒否。slice型を要求 |
| BUF-01.slice | `var b:buffer; _ = b[0:1]` | 拒否。slicingの型条件を満たさない |
| BUF-01.slice-conversion | `var b:buffer; _ = b as []u8` | 拒否。型変換の条件を満たさない |
| BUF-01.iteration | `var b:buffer; for v in b { _ = v }` | 拒否。反復対象の型条件を満たさない |
| BUF-01.raw-outside-unsafe | `var b:buffer; _ = b as raw *u8` | 拒否。変換に`unsafe`が必要 |
| BUF-01.raw-operand | `var b:buffer; unsafe { _ = b as raw *u32 }` | 拒否。変換先の型が不適合 |
| BUF-01.named-raw-destination | `var b:buffer; unsafe { _ = b as Addr }` | 拒否。変換先に`raw *u8`そのものを要求 |
| BUF-01.forge | `unsafe { _ = (0 as raw *u8) as buffer }` | 拒否。型変換の条件を満たさない |
| BUF-01.asm-handle | `var b:buffer; unsafe { asm (r1 <- b) { ADD r1, r0, r0, 0 } }` | 拒否。asm bindingの型条件を満たさない |
| BUF-01.asm-handle-output | `var b:buffer; unsafe { asm (r1 -> b) { ADD r1, r0, r0, 0 } }; _ = b` | 拒否。asm bindingの型条件を満たさない |
| BUF-01.runtime-length | `const n = len(alloc(0)); _ = n` | 拒否。`len`の結果は実行時値 |

## 実行時の共通条件
<!-- ond-spec-id: conformance/cases/buffer-execution-conditions -->

Kagura v1、ABI `ond-kagura-v4`、Contract revision 14を用いる。\
実行環境は基点`0x1000`から96 KiBのRAM、8 KiBのstackを使用する。\
32 bit wordの入出力を受け付けるメモリマップ領域を`0x20000000`から512バイト置く。\
入力番号を`0x20000000`に置き、出力wordを`0x20000100`と`0x20000104`に置く。\
各caseを独立して起動し、出力を`0xdeadbeef`で初期化してから、[起動時の状態](../../targets/kagura-v1/gc.md#起動時の状態)を準備して`main`を実行する。\
終了・fault時に出力wordを比較し、正常終了では終了code 0、faultでは終了経路へ到達せず指定のCPU fault codeを観測する。

## 共有、アクセスとfault
<!-- ond-spec-id: conformance/cases/buffer-access -->

| Case ID | 入力番号 | 結果 | 第1出力 | 第2出力 |
| --- | ---: | --- | ---: | ---: |
| BUF-01.shared | 0 | 正常終了 | 0 | 42 |
| BUF-01.zero-index | 1 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.zero-raw | 2 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.bounds | 3 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.deferred-free | 4 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.double-free | 5 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.freed-raw | 6 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.freed-read | 7 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.rhs-frees-assignment | 8 | INVALID_INSTRUCTION | 123 | 9 |
| BUF-01.rhs-frees-compound | 9 | INVALID_INSTRUCTION | 123 | 0xdeadbeef |
| BUF-01.allocation-overflow | 10 | INVALID_INSTRUCTION | 0 | 0xdeadbeef |
| BUF-01.reuse-after-free | 11 | INVALID_INSTRUCTION | 0 | 42 |

入力0では構造体と配列に格納したハンドルを引数と戻り値でコピーし、添字とraw pointerで共有するバイトを読み書きする。\
入力4では、登録後に引数に使った変数を書き換えてから戻ることで、`free`の対象が登録時に確定することを判定する。\
入力8と9では左辺のbaseとindexを一度ずつ観測し、右辺が同じハンドルを解放した後の書き込みは停止する。\
単純代入の入力8では先に完了した書き込みが第2出力に残る。\
入力11では解放後に別の領域を確保して更新した後も、古いハンドルからのアクセスが失敗することを比較する。

```ond
package main
type Box struct { buffer:buffer; alloc:u32; free:u32 }
var Root = [1]Box{Box{buffer:alloc(33)}}
var Trace:u32

func get(values:[1]Box) -> buffer { return values[0].buffer }
func report(value:u32) {
    unsafe { *(536871172 as raw *u32) = value }
}
func mark(digit:u32) {
    Trace = Trace * 10 + digit
    unsafe { *(536871168 as raw *u32) = Trace }
}
func pick(b:buffer) -> buffer {
    mark(1)
    return b
}
func index() -> u32 {
    mark(2)
    return 0
}
func release(b:buffer) -> u8 {
    mark(3)
    free(b)
    return 1
}
func later(b:buffer) {
    defer free(b)
    b = alloc(0)
    _ = b
}
func main() {
    var n:u32
    unsafe { n = *(536870912 as raw *u32) }
    mark(0)
    var b = get(Root)
    var zero:buffer
    switch n {
    case 0:
        free(zero)
        free(alloc(0))
        if len(zero) != 0 || len(b) != 33 || b[32] != 0 { trap "initial state" }
        var shift:u32 = 5
        b[1 << shift] = 40
        if b[1 << shift] != 40 { trap "shift index" }
        b[32]++
        b[32]--
        b[1 << shift] += 1
        var ref = &b
        unsafe {
            var ptr = (*ref) as raw *u8
            if (ptr as u32) & 3 != 0 { trap "alignment" }
            ptr[32] += 1
        }
        report(Root[0].buffer[32] as u32)
        free(b)
    case 1:
        report(zero[0] as u32)
    case 2:
        unsafe { _ = zero as raw *u8 }
    case 3:
        b[33] = 1
    case 4:
        later(b)
        report(len(b))
    case 5:
        free(b)
        free(Root[0].buffer)
    case 6:
        free(b)
        unsafe { _ = b as raw *u8 }
    case 7:
        free(b)
        report(Root[0].buffer[0] as u32)
    case 8:
        unsafe {
            *(536871172 as raw *u32), pick(b)[index()] = 9, release(b)
        }
    case 9:
        pick(b)[index()] += release(b)
    case 10:
        _ = alloc(4294967295)
    case 11:
        var old = alloc(46080)
        free(old)
        var replacement = alloc(46080)
        replacement[0] = 42
        report(replacement[0] as u32)
        _ = old[0]
    }
}
```

## ヒープ逼迫時の生存期間
<!-- ond-spec-id: conformance/cases/buffer-pressure -->

[共通実行条件](#実行時の共通条件)で次のsourceを実行する。\
入力0ではsliceとmapに残したハンドルを、連続するmanaged allocationの間と、その後の回収を伴う確保を通して使用する。\
入力1では最初の確保へのハンドルを残さず、次の確保後に残るはずの書き込みを観測する。2個の46080バイト領域と8 KiBのstackだけで96 KiBを超えるため、2回目の確保はtrapで停止する。

| Case ID | 入力番号 | 結果 | 第1出力 | 第2出力 |
| --- | ---: | --- | ---: | ---: |
| BUF-01.reachable-pressure | 0 | 正常終了 | 42 | 0xdeadbeef |
| BUF-01.unreachable-manual | 1 | INVALID_INSTRUCTION | 1 | 0xdeadbeef |

```ond
package main
func garbage() -> []u32 { return make([]u32, 4096) }
func publish(value:u32) {
    unsafe { *(536871168 as raw *u32) = value }
}
func main() {
    var n:u32
    unsafe { n = *(536870912 as raw *u32) }
    if n == 1 {
        alloc(46080)
        publish(1)
        alloc(46080)
        publish(2)
        return
    }
    var cells = []buffer{alloc(4), alloc(4)}
    cells[0][0] = 19
    cells[1][0] = 23
    var byKey = map[u32]buffer{0:cells[0]}
    for i := 0; i < 8; i++ {
        garbage()
    }
    publish((byKey[0][0] as u32) + (cells[1][0] as u32))
    free(byKey[0])
    free(cells[1])
}
```
