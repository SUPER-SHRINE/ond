# Ond for Kagura Target Runtime Contract
<!-- ond-spec-id: targets/kagura-v1/runtime-contract -->

本書はOndのKagura backendが用いる型配置・runtimeの契約を定める。\
具体的なbus配置・ROM形式・起動を担う役割は[責務の定義](../../build/packages.md#責務)に従い、対象実行環境とそのloader・配布ツールが構成する。\
関数呼出規約は[ABI](./abi.md)を参照する。

## 1. Machine Profile
<!-- ond-spec-id: targets/kagura-v1/machine-profile -->

- word size: 32 bit
- address size: 32 bit
- byte addressed
- little-endian
- RAM と MMIO は同じ flat bus address space を共有する
- CPU は `ADD`, `NAND`, `SHIFT`, `MUL`, `LDB`, `LDH`, `LDW`, `STB`, `STH`, `STW`, `JZ`, `CMP` を実装する
- CPU fault は machine を停止して host へ返す

## 2. Address Space
<!-- ond-spec-id: targets/kagura-v1/address-space -->

RAM baseと容量は呼出側が[link設定](../../build/packages.md#compileとlink設定)へ指定する。\
実行環境はRAM、MMIO map、unmapped領域を含むmemory mapと終了経路を定める。\
OndのKagura profileはその配置値と実行環境のmemory map・終了経路を使う。

## 3. RAM Layout
<!-- ond-spec-id: targets/kagura-v1/ram-layout -->

実行可能バイナリのsection、コピー範囲、heap_base、STACK_BOTTOM、STACK_TOPと初期SPは、[配置契約](../../artifacts.md#配置容量と出力範囲)に従う。\
heapはheap_baseから上方向へ、stackはSTACK_TOPから下方向へ成長する。\
stack予約範囲は`[STACK_BOTTOM, STACK_TOP)`であり、heap allocatorはSTACK_BOTTOM以上を割り当てない。

sectionの保存、ロード、zero初期化は[実行可能バイナリ](../../artifacts.md#ロード完了時の状態)を定義元とする。\
配置と命令の個別検査でLinkPlan論理値を使う場合は、その検査に指定されたsection addressとruntime境界を入力とする。

### 3.1 Heap allocator
<!-- ond-spec-id: targets/kagura-v1/heap-allocator -->

heapは`heap_base`から`STACK_BOTTOM`までの領域をallocationへ提供する。\
allocationの共通保証は[言語のメモリ管理](../../language/v1/execution.md#メモリ管理)、回収とmetadataは[GC](./gc.md)に従う。

allocationは[言語の停止条件](../../language/v1/execution.md#メモリ管理)を満たす。\
bufferの要求サイズ`n > 4294967284`はサイズ超過とする。\
範囲内の要求で必要な領域を確保できない場合はheap確保の失敗とする。\
zero-sizeの型でも、物理storageを要する場合は[ゼロサイズの境界](#32-ゼロサイズとaggregate-access)に従う。

allocationに用いるaddressの選択、探索順、header、block分割・結合、heap cursorの更新方式は実装裁量とする。

### ゼロサイズとaccessの境界
<!-- ond-spec-id: targets/kagura-v1/mir-boundary-decisions -->

外部から観測されるゼロサイズstorageとaggregate accessは以下の規則に従う。

### 3.2 ゼロサイズとaggregate access
<!-- ond-spec-id: targets/kagura-v1/mir-zero-sized-types -->

空structはsize 0、alignment 1、`[0]T`はsize 0、alignmentは要素型`T`のalignmentとする。\
物理storageを要する場所ではnilと区別するため最低1 byteを予約し、型sizeは0を維持する。\
allocationの結果は[heap契約](#31-heap-allocator)に従う。

### 3.3 Ordered aggregate access
<!-- ond-spec-id: targets/kagura-v1/mir-ordered-aggregate -->

aggregateのaccess対象はstructのfieldとarrayのelementであり、struct宣言順、array index昇順に再帰してscalar accessを行う。\
aggregate copyはsource snapshotの読取完了後にdestinationへ書く。\
途中accessがfaultした場合は完了済みwriteとMMIO副作用を保持し、その場で実行を停止する。\
アクセス順序そのものを観測可能な契約として保持する。\
[非公開ローカル集約値](#34-非公開ローカル集約値)に限り、その節の条件でRAM accessを省略できる。

### 3.4 非公開ローカル集約値
<!-- ond-spec-id: targets/kagura-v1/private-local-aggregate -->

Kagura v1では、sourceの評価でアドレスを取得した値、pointer、MMIOやABIが参照するstorageを、各契約に従って保持する。\
そのstorageの観測可能な書込み結果、アクセス回数・幅・順序とアクセスに伴うfault、停止前に完了した副作用を維持する。

このstorageに該当しないローカル集約値、scalarやsnapshotの一時値は、その論理値と生存期間を保つ任意の場所で保持できる。\
この範囲ではRAMへの格納を省略でき、必要な実体だけを配置し、同時に生存しない値のslotを再利用できる。\
同じ裁量を言語の関数と演算の評価に用いる補助処理に適用する。\
source snapshotはdestination更新前に確定し、各要素の値、浮動小数点型の格納bits、演算・変換・比較の結果とfaultを保持する。

実際に使うframeは[call規約](./abi.md#6-stack-frame)、[stack容量検査](./abi.md#7-stack-overflow)、[unwind記録](../../debug-metadata/v1.md)を満たす。

## 4. Startup
<!-- ond-spec-id: targets/kagura-v1/startup -->

loaderは[責務の定義](../../build/packages.md#責務)に従ってsectionのロードとzero初期化、SPの設定を行い、linkされたruntime entryへ制御を渡す。\
実行可能バイナリのexternalとselfのloader、および制御移行時の状態は、[起動方式](../../artifacts.md#外部起動とセルフ起動)と[ロード契約](../../artifacts.md#ロード完了時の状態)に従う。\
loaderは[GCの初期状態](./gc.md#起動時の状態)を準備してからentryへ制御を渡す。\
entryは[言語の初期化順序](../../language/v1/execution.md#初期化とエントリ)に従ってinitializerを呼び、最後にmainを呼ぶ。\
mainから戻った際の制御経路は[link.exit](../../build/packages.md#compileとlink設定)に従う。

## 5. Data Layout
<!-- ond-spec-id: targets/kagura-v1/data-layout -->

以下の式では`size(T)`を型`T`のbyte単位のサイズ、`alignment(T)`をbyte単位のアラインメントとする。

| Type | Size | Alignment |
| --- | ---: | ---: |
| `u8`, `i8`, `bool` | 1 | 1 |
| `u16`, `i16` | 2 | 2 |
| `u32`, `i32`, `f32`, `q16`, `raw *T` | 4 | 4 |
| `u64`, `i64`, `f64`, `q32` | 8 | 4 |
| managed reference `*T` | 8 | 4 |
| 関数値 | 8 | 4 |
| `string` | 12 | 4 |
| slice `[]T` | 16 | 4 |
| map `map[K]V` | 4 | 4 |
| `buffer` | 4 | 4 |
| interface | 12 | 4 |

- guest type の最大 alignment は 4 byte とする
- `bool` は memory 上の `0` を false、非 `0` を true とする
  - compiler は `0` または `1` を store する
- 浮動小数点型は[定義された格納bits](../../language/v1/runtime-behavior.md#floating-point-arithmetic)、固定小数点型は[格納整数のbits](../../language/v1/types.md#型)をlittle-endianで配置する
- `raw *T` は32-bit bus addressをlittle-endianで格納する
- `*T` は32-bitのbase address、32-bitのoffsetの順にそれぞれlittle-endianで格納する
  - `nil`はbase addressとoffsetがともに0の値とする
  - non-nilの参照ではbase addressがstorageの0以外の先頭address、offsetは対象までのbyte距離であり、実効addressはbase addressとoffsetの和となる
- `[]T` はbase address、start element index、length、capacityを各little-endian `u32`で格納し、alignmentは4、sizeは16 byteとする
  - base addressはbacking blockの先頭address、startはelement indexである
  - backing blockのoffset 0にはcapacityをlittle-endian `u32`で置き、要素cellはoffset 4から`size(T)` strideで並べる
  - `s[i]`の実効addressは`base + 4 + (start + i) * size(T)`とする
  - `&s[i]`は同じbaseと実効addressまでのbyte offsetを保持し、slice headerのcopyやgrowthの後も対象backing blockを指す
- map値は1個のlittle-endian `u32`で格納する。nilは`0`、非nilは当該mapのmanaged heap storageのpayload先頭addressとする
- 関数値はcode addressとenvironment baseをこの順のlittle-endian `u32`で格納する。nil値は両wordを`0`とする。[関数値のABI](./abi.md#9-function-value)を適用する
- `buffer`は1個のlittle-endian `u32`で格納する。zero valueは`0`、確保した値は共有状態を保持するmanaged descriptorの先頭アドレスとする
- `string`はbacking storageのbase address、start byte index、lengthをこの順のlittle-endian `u32`で格納する。zero valueは3 wordすべてを`0`とする。backing storageは先頭からbyte列を保持し、byte読み取りの実効addressは`base + start + i`とする
- interface値はreceiverのmanaged storageのbase address、storage先頭からreceiverまでのbyte offset、[interface table](./abi.md#interface-dispatch)の絶対addressをこの順に`u32`で格納する
  - nil interfaceは3 wordすべて0とする
  - backing block size `4 + capacity * size(T)`は数学的整数で検査し、2^32-1 byteを超えない
- `[N]T` は header のない連続した `N` 要素とし、alignment は `alignment(T)`、size は `N * size(T)` とする
  - 要素型の size には padding を含む
  - `N = 0` または `size(T) = 0` の積は `0` とする
- struct field は宣言順に置く
  - 各 field の開始 offset は、直前の field の開始 offset と size の和（先頭 field では `0`）を、その field の alignment の倍数へ切り上げた値とする
  - struct の alignment は field の alignment の最大値とし、size は最後の field の開始 offset と size の和を struct の alignment の倍数へ切り上げた byte 数とする
- 配列型と struct 型の size は `2^32-1` byte 以下でなければならず、上限を超える型は compile error とする
  - 配列の積、struct の field 位置、size と末尾 padding は数学的な整数で計算して判定する
  - 推論長配列には長さの確定後に適用する
  - 値の生成や layout 問い合わせの有無にかかわらず、未使用の型宣言、pointer の参照先、入れ子の型を含め、各型に適用する
- zero-size型のsize/alignment、addressable storageとheap結果は[ゼロサイズの境界](#32-ゼロサイズとaggregate-access)に従う
- padding byte の値は観測可能な意味を持たない

sizeが8 byteのscalarは、格納の先頭wordとその次のwordに対する2回の独立した32-bit data-bus accessで転送する。\
先頭wordから順にアクセスし、copyでは両wordの読取り完了後に書込みを始める。\
一方のaccessだけが完了して停止した場合は、完了済みの効果を保持する。

全型の zero value は全 byte が `0` の表現とする。

例えば `[4294967295]u8` の size は上限内だが、`[1073741824]u32` の size は `2^32` byte なので型として拒否する。\
型の size 上限とは別に、実際の storage 配置と heap 確保には[メモリ管理](../../language/v1/execution.md#メモリ管理)の規則が適用される。

## 6. Raw Pointer Access
<!-- ond-spec-id: targets/kagura-v1/raw-pointer-access -->

- `raw *T`の値はバスaddressを表す
- [raw pointerの変換](../../language/v1/static-checking.md#型)で`u32`と`raw *T`の間を変換した結果は、同じ32-bit addressを持つ
- `p[i]`の実効addressは`(p + i * size(T)) mod 2^32`とする
- 自然alignmentを満たす有効addressでは、許可されたscalar型の格納幅で1回のtyped data-bus accessを行う
- 実効addressが指すmemoryまたはMMIOのaccess可能範囲、pointerの生存期間、read/write権限とalignmentは利用側の成立前提とする
- バスは実効addressの実体を参照し、配置されたstack、heap、startup segment、読み取り専用領域、MMIOを実行環境のmemory mapに従って扱う
- accessの順序は[式と代入の評価](../../language/v1/runtime-behavior.md#代入評価)に従い、バスでfaultした場合は完了済みの効果を保持して停止する

## 整数剰余計算での商の再利用
<!-- ond-spec-id: targets/kagura-v1/integer-remainder-quotient-reuse -->

Kagura v1では、`u8`、`i8`、`u16`、`i16`、`u32`、`i32`のbuiltin剰余`a % b`に対し、同じ関数の評価経路で先に正常完了したbuiltin除算の商`q`を再利用できる。\
剰余に到達する各経路で、除算と剰余の対応するoperandがそれぞれ同じ型と同じ値を持つと証明できる場合、剰余の算術処理を`a - q * b`で置き換えられる。\
積と差は[整数演算](../../language/v1/runtime-behavior.md#integer-arithmetic)に従って剰余の型の幅で折り返す。

置換の前後で対応するsource評価は、operandの型と値、その評価が入力として使うstorageの内容、同じaccessに対するbusの応答条件が等しいときに比較する。\
置換は元のoperand評価と、sourceの評価に伴う観測可能な読取り・書込みおよび検査の回数と順序を保持する。\
どちらの実行でも到達する処理は、演算結果、faultの成立条件・種別・順序、faultに対応する元のsource位置とdebug上の意味分類、停止前に完了した書込みとMMIO副作用を保持する。\
算術処理の置換自体が到達する処理を変え得るのは、剰余の補助処理のframeを省いたことで[stack容量検査](./abi.md#7-stack-overflow)の成否が変わる場合に限る。

sectionとheap_baseの配置は[配置契約](../../artifacts.md#配置容量と出力範囲)に従い、heapが割り当てに使う範囲は[heap allocator](#31-heap-allocator)の規則で定まる。

## 非公開mapの反復値の再利用
<!-- ond-spec-id: targets/kagura-v1/private-map-iteration-value-reuse -->

Kagura v1では、同じ関数で生成した非公開の`map[u32]u32`について、[`for ... in`の反復](../../language/v1/statements.md#collection-iteration)が現在のentryから読んだvalueを、反復本体の[map読取り](../../language/v1/builtins.md#map操作)に再利用できる。\
非公開mapは、mapの実体とその参照が関数内に留まり、関数外の処理やアドレス経由のアクセスから実体を参照・変更できないと証明できるmapとする。

対象の読取りに到達する各経路について、次の条件をすべて証明する。

- 現在の反復で、保持したmapからentryのkeyとvalueを既に正常に読み取っている
- map operandはその反復が保持したmapと同じ実体を参照する
- key operandは現在のentryから得たkeyのsnapshotと同じ値であり、そのkeyは[組み込みの照合](../../language/v1/types.md#keyの型と照合)で自らに一致する
- 反復でentryを読み取ってから対象の読取りまでにmapの内容を更新せず、同じentryが照合で見つかる

この条件下ではmap読取りの第1結果を反復時のvalueのcopyとし、2結果形式の第2結果を`true`とする実装が許される。\
置換は元のoperand評価の回数と順序、反復状態の初期化と次のentryへの進行、反復時のkeyとvalueの読取り、値のcopy、[GCによる生存期間](./gc.md#回収とsafepoint)、および[stack容量検査](./abi.md#7-stack-overflow)の成否を維持する。\
省略できる観測は、元のoperandの評価完了後に、非公開mapの読取りの内部で再度entryを照合しそのvalueを読み取るためだけに行うRAM accessと、そのaccess固有のfaultに限る。\
一時値の配置は[非公開ローカル集約値](#34-非公開ローカル集約値)の規則に従う。\
その他の観測可能なaccessとfaultの成立条件・種別・順序、対応するsource位置とdebug上の意味分類、および停止前に完了した副作用を保持し、実際にfaultした命令は[Faultと観測結果](#faultと観測結果)に従う。

置換の前後では、対応するsource評価が入力とするstorageの内容と、対応するaccessへのbus応答条件をそろえて比較する。\
各成果物のsectionとheap_baseは[配置契約](../../artifacts.md#配置容量と出力範囲)に従い、heapの確保範囲は[heap allocator](#31-heap-allocator)の規則で定まる。

## 7. Project Configuration
<!-- ond-spec-id: targets/kagura-v1/project-configuration -->

project、manifestとsource探索は[package build](../../build/packages.md#manifestとsource探索)を定義元とする。\
実行可能バイナリの永続設定は[compileとlink設定](../../build/packages.md#compileとlink設定)、配置は[実行可能バイナリ](../../artifacts.md#配置容量と出力範囲)に従う。

## Faultと観測結果
<!-- ond-spec-id: targets/kagura-v1/fault-observations -->

KaguraのCPU faultは[固定snapshot](./README.md#参照するkagura規範)のcodeとfaulting_pcを保持し、その場でCPUを停止してhostへ制御を返す。\
faulting_pcは実際にfaultした命令のPCである。\
debug metadataは次の意味分類を加え、CPU fault codeを変更しない。

| Ondの条件・観測操作 | Kagura CPU fault | debug operation |
| --- | --- | --- |
| builtin配列、slice、文字列またはbufferのbounds check失敗 | INVALID_INSTRUCTION | BoundsCheck |
| runtime整数または固定小数点の除数zero | INVALID_INSTRUCTION | DivisionByZero |
| runtime signed minInt/-1 | INVALID_INSTRUCTION | SignedDivisionOverflow |
| [zero bufferのraw pointerへの変換](../../language/v1/builtins.md#buffer操作) | INVALID_INSTRUCTION | InvalidConversion |
| [解放済みbufferの操作](../../language/v1/builtins.md#buffer操作) | INVALID_INSTRUCTION | ExplicitTrap |
| [bufferの確保サイズ超過またはheap確保の失敗](../../language/v1/builtins.md#buffer操作) | INVALID_INSTRUCTION | ExplicitTrap |
| runtimeの数値変換不成立 | INVALID_INSTRUCTION | InvalidConversion |
| runtimeの固定小数点算術の範囲外 | INVALID_INSTRUCTION | FixedPointOverflow |
| [stack確保時の容量不足/underflow](./abi.md#7-stack-overflow) | INVALID_INSTRUCTION | StackOverflow |
| explicit trap | INVALID_INSTRUCTION | ExplicitTrap |
| [nil mapへの代入とentry数の範囲超過](../../language/v1/builtins.md#map操作) | INVALID_INSTRUCTION | ExplicitTrap |
| [nilの関数値の呼出し](../../language/v1/runtime-behavior.md#関数呼出し) | INVALID_INSTRUCTION | ExplicitTrap |
| [nil interfaceのmethod呼出し](../../language/v1/types.md#interface) | INVALID_INSTRUCTION | ExplicitTrap |
| raw load/storeのalignment違反 | UNALIGNED_ACCESS | MemoryRead/MemoryWrite |
| fetch/indirect jumpのPC alignment違反 | UNALIGNED_PC | 対応rangeがあればそのoperation |
| fetch/load/storeでbusがaccessを拒否 | BUS_FAULT | load/storeはMemoryRead/MemoryWrite、fetchは対応rangeのoperation |

解放済みbufferの操作によるtrapはアクセス式、代入、変換式または組み込み呼出しのsource spanに対応し、debug messageは`buffer has been freed`とする。\
bufferの確保サイズ超過とheap確保失敗のdebug messageは、それぞれ`managed allocation size overflow`と`managed allocation failed`とする。

interfaceがnilである場合のtrapは、直接呼出しではcall式、[method値](../../language/v1/types.md#method値)の呼出しではreceiverを束縛したselector式のsource spanに対応する。debug messageは`nil interface method call`とする。\
nil関数値のtrapは元のcall式のsource spanに対応し、debug messageを`nil function call`とする。\
case表の`InvalidInstruction`、`BusFault`はそれぞれINVALID_INSTRUCTION、BUS_FAULTを表す。

faultした命令自身の副作用は固定CPU/bus規範に従い、その前に完了したwriteとMMIO effectは保持する。\
Ondの後続処理とdeferはそのfaultから実行を再開しない。
