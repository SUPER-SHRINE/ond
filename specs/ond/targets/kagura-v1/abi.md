# Ond ABI for Kagura v1
<!-- ond-spec-id: targets/kagura-v1/abi -->

本書は target `kagura-v1` の関数呼び出し規約 `ond-kagura-v4` を定義する。\
値の memory layout は [Ond for Kagura Machine Profile v1](./machine.md) に従う。

## 1. Registers
<!-- ond-spec-id: targets/kagura-v1/abi-registers -->

| Register | Role | Preservation |
| --- | --- | --- |
| `r0` | zero | fixed |
| `r1..r6` | argument / result | caller-save |
| `r7..r11` | general purpose | callee-save |
| `r12..r13` | temporary | caller-save |
| `r14` | stack pointer | fixed role |
| `r15` | link register | caller-save |

callee が使用した `r7..r11` は return 前に元の値へ戻す。\
caller は call を越えて必要な caller-save register を保存する。

関数内の長距離分岐のtaken経路では`r12/r13`がscratchとなり、生成元は分岐を越えるlive値をこれらのregisterから退避する。\
Objectの`CallSlot`/`JumpSlot`によるlinker thunkは`r12`だけを変更し、`r1..r11`、`r13`、SP、元のcallが設定した`r15`を保持する。\
`JumpSlot`の生成元もtaken経路の`r12`をdeadにする必要がある。\
通常のcall規約だけから関数内jumpでのclobberを推論してはならない。\
形式・予約領域・return経路は[linkingのslot契約](../../linking.md#callslotjumpslot-relocation)を参照する。

## 2. Call Boundary
<!-- ond-spec-id: targets/kagura-v1/abi-call-boundary -->

- stack は full descending とする
- loaderが設定する初期r14は[STACK_TOP](./machine.md#3-ram-layout)とし、call直前とcallee entryのr14も4-byte alignedとする
- callee entry 時の `r14` を `CFA` と呼ぶ
- return address は `r15` に置く
- stack 上の ABI word は 4 byte とする
- stack object の alignment は `min(natural_alignment, 4)` とする

本章の`RET`と`CALLR rN, 0`は、[固定Kagura snapshot](./README.md#参照するkagura規範)のCPU §7のJZに対する次のaliasを表す。\
PとRは命令開始時のPCとregister値であり、正常完了時の状態変化は次のとおりである。

| Alias | JZ展開 | 正常完了時の状態 |
| --- | --- | --- |
| RET | `JZ r0,r0,r15,0` | PC=R15、link writeはr0への書込みとして破棄 |
| CALLR rN, 0（1<=N<=15） | `JZ r15,r0,rN,0` | r15=(P+4) mod 2^32、PC=RN |

表の他のregisterは保持する。\
JZ自身はload/storeを行わず、命令fetchとfaultのbus効果は固定CPU/bus規範に従う。\
N=15の場合もjump先は書込み前のR15である。\
間接jump先のalignment違反はUNALIGNED_PCとなり、fault時の状態保持は固定CPUのfault規則に従う。\
JZのbase register指定r0はPC相対形式を選ぶため、間接callのaddressはr1〜r15に保持する。\
call/returnを生成する命令列は本章のABIを満たす。

## 3. Value Classification
<!-- ond-spec-id: targets/kagura-v1/abi-value-classification -->

| Class | Values | ABI words |
| --- | --- | ---: |
| Direct-1 | 32 bit以下の整数、`f32`、`q16`、`bool`、`raw *T`、map `map[K]V`、`buffer` | 1 |
| Direct-2 | `u64`、`i64`、`f64`、`q32` | 2 |
| Direct-2 | managed reference `*T` | 2 |
| Direct-2 | 関数値 | 2 |
| Direct-3 | `string`、interface | 3 |
| Direct-4 | slice `[]T` | 4 |
| Indirect | array, struct | pointer 1 |

defined typeの分類はunderlying型に従う。\
Direct-1 のうち integer、`bool`、pointer は値を下位 bit に置き、未使用の上位 bit を `0` にする。\
浮動小数点型と固定小数点型はそれぞれの格納bitsをそのまま渡す。\
64-bit数値は低位32 bit、高位32 bitの順にword列へ置く。\
managed referenceは[参照の格納順](./machine.md#5-data-layout)に従い、base address、offsetの順にword列へ置く。\
mapとbufferは[Data Layout](./machine.md#5-data-layout)に従う1 wordのhandleを渡す。\
関数値は[Data Layout](./machine.md#5-data-layout)に従うcode address、environment baseの順に2 wordを置く。\
`string`は同節が定めるbacking base、start byte index、lengthの順に3 wordを置く。\
interfaceは[Data Layout](./machine.md#5-data-layout)に従うbase、offset、table addressの順に3 wordを置く。\
sliceは[Data Layout](./machine.md#5-data-layout)に従うbacking base、start element index、length、capacityの順に4 wordを置く。

Indirect argumentではcallerが値をcaller-owned temporaryへcopyし、その先頭pointerを渡す。\
temporaryと渡したpointerの有効期間はcalleeのreturnまでであり、calleeはその期間内にtemporaryを変更できる。\
callerの元の値はcall後も保持する。

## 4. Arguments
<!-- ond-spec-id: targets/kagura-v1/abi-arguments -->

可変長parameterは[言語の関数呼出し規則](../../language/v1/runtime-behavior.md#関数呼出し)が構成した1個のslice引数として扱う。\
引数は宣言順に処理し、各値のword列を[値の分類](#3-value-classification)から得る。\
hidden argumentを使うときは、次の順でuser argumentの前に置く。

1. memory returnのcaller-owned return areaの先頭address、1 word
2. 間接callのenvironment base、1 word

interface dispatchではenvironment baseに`0`を置き、その直後を[interface dispatch](#interface-dispatch)のreceiverとする。

各引数の全wordが残りの `r1..r6` に収まる間は、順に空いているregisterへ置く。\
全wordが収まらない最初の引数から最後の引数までは、各値の全wordを順に `CFA + 0`、`CFA + 4`、…へ置く。\
stack上の値の先頭と各wordは4-byte alignedとし、word列を連続して置く。\
callerが確保するstack argument areaのsizeはstackへ置くword数の4倍とする。

## 5. Return Values
<!-- ond-spec-id: targets/kagura-v1/abi-return-values -->

戻り値を宣言順に ABI word 列へ変換する。

- すべて Direct で合計 4 word 以下なら `r1..r4` で返す
- Indirect value を含む場合、または合計 5 word 以上なら、すべての戻り値を caller-owned return area へ書く

caller-owned return areaは戻り値を宣言順のfieldとするrecordとして配置する。\
各fieldのoffset、alignment、sizeとrecord全体のsizeは[通常のstruct layout](./machine.md#5-data-layout)に従う。\
たとえば `([1]u8, u8, u16, i32)` のfield offsetは0、1、2、4で、recordのsizeは8 byte、alignmentは4 byteとなる。\
ゼロサイズfieldはsize 0とし、return area全体の物理予約には最低1 byteを使う。

calleeは全戻り値を確定し、各fieldへ型のアクセス幅で書き込む。\
このcopyの途中ではsafepointを実行しない。

## Interface dispatch
<!-- ond-spec-id: targets/kagura-v1/abi-interface-dispatch -->

同じlinked image内に配置したstatic tableを使う。\
tableは4-byte alignedで、little-endianの`u32`によるmethod件数と、その件数分のselector address・adapter addressの組をこの順で保持する。\
組は[method key](../../language/v1/types.md#interface)の名前順、同名の場合は非公開宣言package順とする。\
各keyのselector addressは同じlinked image内で一意に対応し、呼出しは静的に決まるkeyのselector addressに対応するadapterへ制御を移す。\
interface間変換は元のtableを保持し、変換先の各keyに対応する組を用いる。

adapterの通常引数はreceiverのmanaged referenceに続いてmethod signatureの引数を宣言順に並べる。hidden argumentは[引数の規約](#4-arguments)に従う。\
adapterはreceiverの埋め込み経路と宣言されたreceiver種別に応じてconcrete methodへ引数を渡し、[戻り値の規約](#5-return-values)に従って結果を返す。\
adapterからGC safepointへ到達するcallには[call site record](./gc.md#ディレクトリとpackage-table)を適用する。

## 6. Stack Frame
<!-- ond-spec-id: targets/kagura-v1/abi-stack-frame -->

callee は `CFA` より低い address に、4-byte の倍数の frame を確保する。

```text
high address
CFA + 0       incoming stack arguments
CFA - 4       saved r15, when needed
              saved callee-save registers
              locals, spills, indirect copies
r14 + 0       outgoing stack arguments
low address
```

- nested call を行う関数は call 前に return address を保存し、return 前に `r15` へ戻す
- outgoing argument area は child call に必要な最大サイズを frame 内へ確保し、call ごとに再利用できる
- memory return area と child call の outgoing argument area は重ねない
- 実体を置くlocal scalar slotには型の格納に必要な容量を確保し、aggregateは通常のmemory layoutを使う

標準 prologue と epilogue:

1. `old_sp - frame_size` を checked 計算し、`STACK_BOTTOM` 以上であることを確認する
2. `r14` から `frame_size` を減算する
3. 必要な `r15` と callee-save register を保存する
4. return 前に保存した register を復元する
5. `r14` に `frame_size` を加算し、`RET` する

`frame_size == 0` の関数は stack 操作と overflow check を省略できる。

## 7. Stack Overflow
<!-- ond-spec-id: targets/kagura-v1/abi-stack-overflow -->

frame を確保する関数は、減算の underflow または `new_sp < STACK_BOTTOM` を検出したら、呼び出しを追加せずその場でCPU trapを実行する。

debug sidecarの対応rangeには`StackOverflow`を記録する。\
この経路は停止時点のstack容量でtrapを完了して実行を終了する。

stack容量は[非公開ローカル集約値と一時値](./machine.md#34-非公開ローカル集約値)の配置裁量や[狭い整数とf32の実行時往復変換](../../language/v1/types.md#狭い整数とf32の実行時往復変換)の省略を反映した実行時のframeに対して検査する。\
同じsource入力とstack設定でも、使用するframeによって確保の成否が変わり得る。

[整数剰余計算での商の再利用](./machine.md#整数剰余計算での商の再利用)で省いた剰余の補助処理のframeも、容量検査の対象に含めない。\
この補助処理のframe確保を省くことで、その確保に失敗するはずだったstack容量でも、元の剰余の位置から評価を続けられる。

## 8. Bounds Error
<!-- ond-spec-id: targets/kagura-v1/abi-bounds-error -->

bounds checkの失敗は呼び出しを追加せず、その場でCPU trapを実行する。\
追加のstack frameやheap allocationに依存せず、debug sidecarの対応rangeには`BoundsCheck`を記録する。

## 9. Function Value
<!-- ond-spec-id: targets/kagura-v1/abi-function-pointer -->

関数値のcode wordは4-byte alignedの32-bit entry addressとする。environment wordはcapture storageのmanaged base addressであり、captureしない関数値では`0`とする。トップレベル関数から得た関数値のcode wordは、引数を通常のdirect call順へ渡すadapterのentry addressとする。関数literalのcalleeは、environmentからcapture storageを参照するときにbaseへoffset `0`を適用する。

関数値の間接callでは[引数の規約](#4-arguments)に従ってhidden environmentを渡し、code addressが非zeroなら[CALLR register, 0](#2-call-boundary)で制御を移す。calleeとargumentsの評価が完了し、code addressがzeroであれば[target fault](./machine.md#faultと観測結果)を発生させる。

## 10. Stack frame容量
<!-- ond-spec-id: targets/kagura-v1/large-stack-frame -->

frameとincoming引数offsetは32-bit checked範囲で表し、signed-16-bitを超えるoffsetも成立する。\
slot予約、alignment、frameとincoming領域の合計が32-bit範囲を超える入力はcompile errorとなる。\
stack addressの計算はSP、既に設定された引数とアクセス対象外のlive値を保持する。

frame確保は32-bitのframe sizeで減算underflowと`STACK_BOTTOM`を検査し、成功後にSPの更新とframeへの書き込みを行う。\
return時はSP、callee-save、`r15`を復元し、`r1..r4`の戻り値を保持する。\
実行時のstack容量不足は[Stack Overflow](#7-stack-overflow)のfaultとなる。\
型のsizeが32-bit範囲に収まることと、配置先の実メモリ容量に収まることはそれぞれ検査する。
