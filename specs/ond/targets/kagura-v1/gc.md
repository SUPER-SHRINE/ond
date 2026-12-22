# Kagura v1のGC
<!-- ond-spec-id: targets/kagura-v1/gc -->

本書はtarget `kagura-v1`、ABI `ond-kagura-v4`、[成果物Contract revision 14](../../artifacts.md#版識別と互換条件)のmanaged storageとGC metadataを定義する。\
確保の結果と参照先の生存期間は[言語のメモリ管理](../../language/v1/execution.md#メモリ管理)に従う。

## 回収とsafepoint
<!-- ond-spec-id: targets/kagura-v1/gc-safepoints -->

heap allocationは、その時点で有効なrootから到達するstorageを識別して不要なheap領域を回収できるsafepointとする。\
rootは参照を含むglobalの値と、実行中の評価および中断中のcallerの継続が必要とするmanaged referenceを含む。\
配列やstructに格納された参照を辿り、各参照のbase addressが指すstorageをその全体として扱う。\
interface値と文字列値はbase wordが指すstorageを生存させる。関数値はenvironment wordが指すstorageを生存させる。storage内の参照は型記述子を使って辿る。\
buffer値は共有状態のdescriptorを生存させる。バイト領域の解放条件は[言語のメモリ管理](../../language/v1/execution.md#メモリ管理)に従う。\
同じstorageの内側を指す参照も、そのstorageを生存させる。\
生存しているstorageのアドレスを回収時に移動しない。

allocatorへ制御を移すcallと、allocationへ到達し得るcallは[call site record](#ディレクトリとpackage-table)を持つ。\
停止中のframeのrootは、call時にrecordが示すstack slotから読めるように保持する。\
registerに保持するrootも、そのcall前に対応するstack slotへ格納する。\
中断中のcallerのframeは、保存したreturn addressとframe sizeで順に辿る。\
間接returnのcopyのsafepoint制約は[ABIの戻り値](./abi.md#5-return-values)に従う。

## 関数の一時領域
<!-- ond-spec-id: targets/kagura-v1/gc-function-temporary-storage -->

`make`、要素を持つslice literal、容量を超える`append`が確保するslice backing storageのうち、要素がmanaged referenceを含まないものと、連結で生成する文字列のbacking storageを一時領域の候補とする。\
実装は確保箇所が同じ関数呼出し中に高々一度実行され、storageとその参照がその呼出しの存続中だけ使われると証明できる候補を一時領域にできる。\
候補の選択は実装の裁量とし、[言語のメモリ管理](../../language/v1/execution.md#メモリ管理)の保証を保つ。

一時領域は通常のmanaged allocationと同じheap容量を使う。\
選んだ領域は所有する呼出しが存続する間、同じアドレスで保持する。\
一時領域の内容にはmanaged referenceが含まれないため、collectionでは領域の内容を走査せずに保持する。\
所有する呼出しが正常に戻るときは、登録した`defer`の実行とnamed resultの最終値の読出しを終えてから、callerに制御を渡すまでにその呼出しの一時領域を再利用可能にする。\
他の呼出しが所有する一時領域には、その所有する呼出しの生存条件を適用する。

## ディレクトリとpackage table
<!-- ond-spec-id: targets/kagura-v1/gc-tables -->

ディレクトリ、package table、型記述子を既存の`Rodata`に置く。\
全fieldは4-byte alignedなlittle-endianの`u32`とし、address fieldは最終配置後の絶対アドレスを表す。\
Object内のaddress fieldは[Abs32](../../linking.md#relocationと中継slot)で解決する。

| 構造 | 格納順 |
| --- | --- |
| ディレクトリ | version `1`、package table数`P`、`P`個のpackage table address |
| package table | version `1`、global root数`G`、call site数`S`、`G`個のglobal root record、`S`個のcall site record |
| global root record | global storage address、型記述子address |
| call site record | call命令address、frame size、保存return addressのslot offset、root数`R`、`R`個のframe root record |
| frame root record | root slot offset、型記述子addressまたは`0` |

package tableは、そのpackageが定義する全global rootとcall siteを含む。\
GCを使うlinked imageのディレクトリには、global rootまたはcall siteを持つ全packageのtable addressを格納する。\
直接call・間接callとも、recordとの照合に使うreturn addressはcall命令addressに4を加えた値とする。\
direct callのslotをlinkerが書き換える場合も[call slotの戻り経路](../../linking.md#callslotjumpslot-relocation)はこの照合を保つ。\
frame sizeとslot offsetの単位はbyteであり、slot offsetは当該call時のSPを起点に数える。\
callerのSPはその直下のcalleeのSPにframe sizeを加えて求め、最初のstack topへ達するまで照合を続ける。

## 型記述子
<!-- ond-spec-id: targets/kagura-v1/gc-descriptors -->

型記述子は、値の格納域からmanaged referenceのbase wordを取得する規則を表す。\
global rootではglobal storage address、frame rootではslot address、heap storageではその先頭を走査の起点とする。\
型記述子のtagと引数は次の順に格納する。

| Tag | 後続word | 起点address `A`での走査 |
| --- | --- | --- |
| `1` | 0個 | `A`からmanaged reference、slice、文字列、map、bufferまたはinterface値の先頭wordをbase addressとして読む |
| `2` | 要素数`N`、stride`D`、要素の型記述子address | `0 <= i < N`の各`A + i × D`を要素の型記述子で走査する |
| `3` | field数`F`、`F`組のfield offsetと型記述子address | 各fieldについて`A + offset`をその型記述子で走査する |
| `4` | element stride`D`、要素の型記述子address | heap payload `A`の先頭wordから要素数 `N`を読み、`0 <= i < N`の各`A + 4 + i × D`を要素の型記述子で走査する |

strideとfield offsetは[Data Layout](./machine.md#5-data-layout)のbyte単位の値とする。\
fieldの列には、直接または配列・structを介してmanaged referenceを含むfieldを宣言順に置く。\
関数値の型記述子はtag `3`のfieldを1件持ち、offset `4`にtag `1`を適用する。直接のframe rootとして記録する場合は、関数値のenvironment wordのslotへbase読み取りを適用できる。\
frame root recordの型記述子fieldが`0`の場合はslotの1 wordをbase addressとして読む。\
base addressに対応するheap storageが生存している間は、その型記述子に従ってさらに参照を辿る。

## Link時のmetadata検査
<!-- ond-spec-id: targets/kagura-v1/gc-link-validation -->

linkerは[Objectの共通成立条件](../../linking.md#symbol解決と配置)を検査し、GC用の[予約symbol](../../artifacts.md#link-symbolの名前と所属)を持つObject内のtableと関連recordを照合する。\
型記述子、call siteのsymbol、またはGCディレクトリ・状態への参照を含むObjectは、対応するpackage tableを1個持つ。\
package tableは`Rodata`のExported Object symbolとし、予約prefixに続く部分を所属Objectの名前と一致させる。\
tableのversionと件数は実際のrecord列を過不足なく表す。\
package tableと型記述子のsymbol参照は、addend 0のAbs32 relocationで同じObjectの対応symbolを参照する。

型記述子は同じ`Rodata`内でpackage tableより前に置くLocal Object symbolとし、子を持つ記述子は先行する型記述子を参照する。\
記述子が読むbyte範囲は、tag 1では4 byte、配列では最後の要素が読む範囲の末尾、structでは最後の対象fieldが読む範囲の末尾で定まる。\
配列の要素数とstructの対象field数は正とする。\
配列strideとstruct field offsetは4の倍数とし、隣接する走査範囲は互いに分離する。\
tag 4はheap payloadに用いる。slice backing storageでは`N`をcapacity、strideを要素型`T`のbyte単位のサイズとし、各cellは[Data Layout](./machine.md#5-data-layout)のslice backing layoutに従う。\
受け渡したmap handleから到達可能なentryのkeyとvalueには、生存中の他の値と同じ走査を適用する。\
走査の範囲端はu32の表現範囲に収める。

global rootのsymbolは`Data`または`Bss`にある4-byte alignedなObjectであり、記述子が読む範囲を含む。\
各call siteは`Text`内の一意な4-byte aligned位置に置く、size 4のLocal Object symbolとする。\
frame sizeは正で、frame size、return addressのslot offset、root slot offsetはいずれも4の倍数とする。\
frameは4-byteのreturn address slotと各rootの読取り範囲をすべて含み、return address slotはその範囲と分離する。\
検査条件に違反した入力はlink errorとなる。

## 起動時の状態
<!-- ond-spec-id: targets/kagura-v1/gc-startup -->

linkerは、ディレクトリのアドレスを`Rodata`の予約symbolへ解決する。\
collectorの状態は`Data`の4 wordで、先頭から確保cursor、`heap_base`、`STACK_BOTTOM`、`STACK_TOP`を格納する。\
link時にcursorを`heap_base`で初期化し、残る値には[配置契約](../../artifacts.md#配置容量と出力範囲)で確定したアドレスを格納する。\
loaderは[ロード完了状態](../../artifacts.md#ロード完了時の状態)に従い、global initializerやmainへ制御が到達する前にこの状態を成立させる。
