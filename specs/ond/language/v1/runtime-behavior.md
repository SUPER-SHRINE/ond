# 実行時動作
<!-- ond-spec-id: language/v1-runtime-behavior -->

本書は宣言と式に関する言語の実行時動作を定義する。

## 式の評価
<!-- ond-spec-id: expressions/overview -->

短絡演算を除くoperandと関数argumentはsource順に左から右へ評価する。\
callはcalleeを先に評価し、次にargumentを左から右へ評価する。

| 演算子 | 左辺値 | 値評価対象 | 結果 |
| --- | --- | --- | --- |
| `&&` | `false` | 左辺 | `false` |
| `&&` | `true` | 左辺、右辺 | 右辺値 |
| <code>&#124;&#124;</code> | `true` | 左辺 | `true` |
| <code>&#124;&#124;</code> | `false` | 左辺、右辺 | 右辺値 |

## 宣言値の初期化とcopy
<!-- ond-spec-id: declarations/runtime-initialization-and-copy -->

- 初期値がない`var`は、宣言した型のzero valueで初期化する
- 配列・struct定数は実行時参照のため静的な読み取り専用実体を持つ
- 配列・struct定数を値として`var`へ代入すると値copyを行い、そのcopyは変更できる

## 関数呼出し
<!-- ond-spec-id: functions/runtime-calls -->

関数値は通常のcall式で呼び出す。引数の準備を完了した後、calleeが`nil`なら本体に入る前にtrapで停止する。それ以外のcalleeでは対応する関数本体をargumentsとcapture環境で実行する。

引数の準備では、calleeまたは調整後のreceiverと各argumentの式に[式の評価順](#式の評価)を適用し、それぞれ一度評価する。\
[可変長parameter](./declarations.md#可変長parameter)の引数は、固定argumentに続く記述に応じて次の表で定めた`[]T`値を渡す。

| 末尾のargument | 渡すslice値 |
| --- | --- |
| 省略 | `[]T`のzero value |
| 個別の値が1個以上 | 評価済みの値をsource順に、新しいbacking storageへ[populated slice literal](./types.md#slice)と同じ規則で格納したslice |
| `s...` | `s`のbase、開始要素index、length、capacityを保つview。同じbacking storageを共有する |

個別の値を格納する場合の範囲検査、storageの生存と確保失敗は[Slice view](#slice-viewとappend)と[メモリ管理](./execution.md#メモリ管理)の規則に従う。

Kagura target の関数呼び出し規約は [Ond ABI for Kagura v1](../../targets/kagura-v1/abi.md) に従う。

## 代入評価
<!-- ond-spec-id: statements/runtime-assignment-evaluation -->

- 単純代入`=`は最初に全左辺のbase、index、pointer operandを左から右へ各1回評価して保持し、次に全右辺を左から右へ各1回評価して保持する
- その後、左辺への書き込みを左から右へ行い、配列とsliceの格納先のbounds checkは各書込みの直前に行う
- 後続の格納先で bounds check が失敗しても、それ以前の書き込みは保持する
- 左辺の operand 内で行う配列読み取り（`*P[i]` の `P[i]` など）、`&A[i]` のアドレス取得、および右辺の配列読み取りは、その評価時に bounds check を行う

- compound assignmentは[静的成立条件](./static-checking.md#文)に従って評価する
  - `++`と`--`は数値literal `1` を右operandとする加算と減算をそれぞれ使い、同じ評価順で代入する
  - 左辺のbase、index、pointer operandを左から右へ各1回評価し、代入先を保持する
  - 配列またはsliceの要素を代入先とする場合は、左辺の評価時にbounds checkを行う
  - 対応二項演算の左operandを確定してから、右辺を1回評価する。index要素を指す暗黙参照化では、要素の値を読む代わりに検査済みの参照を渡す
  - 対応二項演算を1回行い、その結果を同じ代入先へ書き込む
- buffer要素を代入先とする場合は[Buffer操作](./builtins.md#buffer操作)のアクセス検査を適用する
- 各代入段階でfaultした場合は後続段階を実行せず、完了済みwriteと他のeffectを保持して停止する

## Managed reference
<!-- ond-spec-id: expressions/managed-reference -->

`&value`は対象のstorageを指す参照を返す。\
配列要素・struct fieldの参照は、それを含むstorageと、その先頭から対象までのoffsetを保持する。\
composite literalの参照取得は[メモリ管理](./execution.md#メモリ管理)に従う。

`*p`の参照外しは、`p`が指すstorageを読み書きまたは参照取得の対象とする。\
structへの参照のbuiltin selector `p.field`は`(*p).field`と同じ操作とする。\
配列への参照`p: *[N]T`の`p[i]`は`(*p)[i]`と同じ操作とする。\
その要素の読取り、代入、`&p[i]`による参照取得には[配列要素の条件](./types.md#配列とstruct)を適用する。\
nilのmanaged referenceを参照外ししようとするとtrapで停止する。

同一型のmanaged referenceの`==`は、両値がnilであるか、両値のbaseとoffsetがともに一致するときにtrueとなる。\
参照先のsizeが0のときもbaseとoffsetを比較する。\
`!=`は`==`の結果を反転する。

## Slice viewとappend
<!-- ond-spec-id: expressions/slice-runtime -->

sliceの要素読取り、書込み、address取得はviewの`start`を加えたbacking storageの要素位置を使う。\
slice式とindex・境界式はsource順に各一度評価する。\
slice literal、`make`、`append`のlength/capacityおよびbacking storageのbyte size、sliceのindexとslicing境界の成立条件を数学的整数で検査する。静的に算出できる不成立はcompile error、実行時に初めて決まる不成立はtrapとする。\
`append`は引数sliceと追加sourceを評価した後、追加前のsource値を保ったまま、必要なcopyを行う。\
既存容量に収まる場合は同じbacking storageを更新し、超える場合は新しいstorageへ既存viewの要素と追加要素を順にcopyする。

## Raw pointer access
<!-- ond-spec-id: expressions/raw-pointer-access -->

Raw pointer dereference `*p`はaddress `p`から要素型Tを一度loadし、`p[i]`はTの値を一度loadする。storeはassignment規則の左辺評価・書込み順に従う。これらの操作は`unsafe` block内に限る。アクセス可能領域、alignment、pointer生存期間および無効addressの結果はtarget規範に委譲する。

## Integer Arithmetic
<!-- ond-spec-id: expressions/integer-arithmetic -->

幅N bitのinteger演算は、以下の値・型・bit規則で定める。\
N-bit表現Bのunsigned値はB、signed値はB<2^(N-1)ならB、それ以外はB-2^Nである。

| 演算群 | operand型 | result型 |
| --- | --- | --- |
| 単項整数演算 `+`, `-`, `^` | `T` | `T` |
| 整数算術・bitwise二項演算 | `T`, `T` | `T` |
| shift | 左辺`T`、count`u32` | `T` |
| 整数比較 | 同一整数型`T`, `T` | `bool` |
- `+`, `-`, `*`, 単項 `-` は数学的結果を modulo `2^N` で wrap する
- 整数の`/`と`%`は上表の同一整数型operandに適用する
- quotient は 0 方向へ丸める
- remainder は `a == (a / b) * b + (a % b)` を満たし、`0` でない場合は被除数 `a` と同じ符号を持つ
- `b == 0` の `/` と `%` は compile-time なら compile error、実行時なら fault とする
- signed division の `minInt / -1` は compile-time なら compile error、実行時なら fault とする
  - 対応する remainder `minInt % -1` は `0` とする
- bitwise演算はoperandの数学的整数値nをn mod 2^N（0以上2^N未満）の`N` bit表現へ射影し、bit位置i（0<=i<N）ごとに次の関数を適用する
  - operand表現A/Bのbitをa_i=floor(A/2^i) mod 2、b_i=floor(B/2^i) mod 2とする
  - `A & B`はa_i × b_i、`A | B`はmax(a_i,b_i)、`A ^ B`は(a_i+b_i) mod 2を結果bitとする
  - `A &^ B`はa_i × (1-b_i)、単項`^A`は1-a_iを結果bitとする
  - 結果bit c_iから表現C=Σ(c_i × 2^i)を構成し、上記のresult型の幅と符号で値を解釈する
- signed comparison は two's-complement の符号付き値、unsigned comparison は符号なし値を比較する
- shift の左 operand と結果は同じ integer 型とする
- shift count の型は `u32` とする
  - integer literal はこの文脈で `u32` として扱う
- shift count `k` の実効値は `k mod N` とする
- left shift は上位 bit を破棄して `N` bit に wrap する
- unsigned right shift は上位を `0`、signed right shift は元の最上位 bit で埋める

## Floating-Point Arithmetic
<!-- ond-spec-id: expressions/floating-point-arithmetic -->

同じ浮動小数点型のoperandにこの節の算術と比較を適用する。\
算術の結果はoperandと同じ型、比較の結果はboolとなる。

| 型 | 形式 | 全幅 W | 指数幅 H | fraction幅 P | bias J | canonical quiet NaN |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| `f32` | binary32 | 32 | 8 | 23 | 127 | `0x7fc00000` |
| `f64` | binary64 | 64 | 11 | 52 | 1023 | `0x7ff8000000000000` |

bit pattern Bに対し、s=floor(B/2^(W-1))、E=floor(B/2^P) mod 2^H、F=B mod 2^P、L=2^H-1として値を定める。

| 条件 | 値 |
| --- | --- |
| E=0かつF=0 | 符号sのzero |
| E=0かつF>0 | (-1)^s × F × 2^(1-J-P) |
| 0<E<L | (-1)^s × (2^P+F) × 2^(E-J-P) |
| E=LかつF=0 | 符号sのInf |
| E=LかつF>0 | NaN |

raw memoryのload/storeと値copyはbit patternを保持する。\
演算でNaNを生成する場合は、結果型のcanonical quiet NaNを返す。\
memoryでのbyte順は[target layout](../../targets/kagura-v1/machine.md#5-data-layout)に従う。

結果型について、符号sと数学的に正確な非負の大きさmの丸めR(s,m)を次のように定義する。\
m=0は符号sのzero、m>=2^(L-J)-2^(L-J-P-2)は符号sのInfとする。\
それ以外のm>0では、k=max(1-J-P,floor(log2(m))-P)とし、m/2^kに最も近い整数qを選ぶ。\
等距離の場合は偶数のqを選び、符号s・大きさq×2^kを結果型にencodeする。\
q=0でも符号sを保持する。

各primitive演算は正確結果を1回だけRで丸め、融合や中間精度によって結果bitsを変えない。\
次の表はNaN入力を最初に判定する。\
符号xorはoperandの符号bitの排他的論理和を表す。

| 演算 | 成立するoperand条件 | 結果 |
| --- | --- | --- |
| 単項+ | NaN以外 | 元のbits |
| 単項- | NaN以外 | zero/Infを含め符号を反転 |
| 全算術 | いずれかがNaN | canonical NaN |
| a+b | 逆符号のInf同士 | canonical NaN |
| a+b | 上記以外でInfを含む | そのInf |
| a+b | 有限値同士で正確和vが非zero | R(v<0ならs=1、他はs=0, abs(v)) |
| a+b | 有限値の正確和がzero | 両operandが-0の場合は-0、他は+0 |
| a-b | NaN以外 | bの符号を反転した加算と同じ結果、追加の丸めなし |
| a*b | Infとzeroの組 | canonical NaN |
| a*b | 上記以外でInfを含む | 符号xorのInf |
| a*b | 有限値同士 | 符号xorと正確な積の大きさをRへ渡す |
| a/b | Inf/Infまたはzero/zero | canonical NaN |
| a/b | Inf/有限値、または非zero有限値/zero | 符号xorのInf |
| a/b | 有限値/Inf、またはzero/非zero有限値 | 符号xorのzero |
| a/b | 有限非zero同士 | 符号xorと正確な商の大きさをRへ渡す |

浮動小数点型のzero divisionは上表の値を返す。\
比較はNaNがあれば`==`はfalse、`!=`はtrue、順序比較はすべてfalseとする。\
それ以外は数値の大小を比較し、-Inf<全有限値<+Inf、+0=-0とする。

浮動小数点型のリテラルは字句から求めた正確値に結果型のRを適用する。\
Infへ丸められるリテラルはcompile errorとし、underflowによるzeroは受理する。\
定数評価にもruntimeと同じprimitive規則を適用し、同じ結果bitsを返す。\
明示変換は[型変換](./types.md#型同一性)に従う。

## Fixed-Point Arithmetic
<!-- ond-spec-id: expressions/fixed-point-arithmetic -->

[固定小数点型](./types.md#型)の算術と比較は、同じ型のoperandに適用する。\
算術の結果はoperandと同じ型、比較の結果はboolとなる。

型の小数部をF bit、S=2^Fとする。\
数学的に正確な数値vの量子化は、v × Sに最も近い整数を選び、等距離なら偶数を選ぶ操作である。\
選んだ整数が型の格納整数範囲内なら、それを結果の格納整数とする。

| 演算 | 算術に用いる正確値、または比較対象 |
| --- | --- |
| 単項 `+`、`-` | operand値、その符号を反転した値 |
| `+`、`-`、`*`、`/` | 数学的な和、差、積、商。除算は除数が非zeroの場合に成立 |
| `%` | 格納整数A、Bに対し、B≠0のとき、格納整数A−trunc(A/B)×Bをそのまま返す。truncは0方向の切り捨て |
| `==`、`!=`、`<`、`<=`、`>`、`>=` | operandの数学値 |

`%`の中間商に型の範囲検査や固定小数点の丸めを適用しない。\
余りが非zeroなら被除数と同じ符号を持つ。\
例えば `1.5 % 1`、`-1.5 % 1`、`1.5 % -1` は固定小数点型の文脈でそれぞれ0.5、-0.5、0.5となる。

単項算術、`+`、`-`、`*`、`/`の正確値と固定小数点型のリテラルには量子化を適用する。\
部分式ごとに結果を確定して後続のoperandとし、定数評価でも各primitiveに同じ規則を適用する。\
量子化した格納整数が範囲外の場合または `/` と `%` の除数がzeroの場合は、定数評価ではcompile error、実行時には[targetのfault](../../targets/kagura-v1/machine.md#faultと観測結果)となる。\
compound assignmentと更新文の評価は[代入評価](#代入評価)に従う。

## 固定小数点のビット演算
<!-- ond-spec-id: expressions/fixed-point-bitwise -->

固定小数点のビット演算は、underlying型が`q16`または`q32`の左operandを取り、その左operandと同じ型の結果を返す。\
単項`^`では唯一のoperandを左operandとする。

| 演算 | 右operandの要求型 |
| --- | --- |
| 単項 `^` | なし |
| `&`、<code>&#124;</code>、`^`、`&^` | 左operandのunderlying型が`q16`なら`u32`、`q32`なら`u64` |
| `<<`、`>>` | `u32` |

右operandを要求型の文脈で型検査し、その型との同一性を要求する。\
右operandが整数定数式なら、[値要求境界](./static-checking.md#integer-constant-arithmetic)としてその値を検査する。\
[式の評価順](#式の評価)に従ってoperandを評価し、左operandの格納幅を`N`とする。\
単項`^`と二項`&`、`|`、`^`、`&^`は[整数演算のbit関数](#integer-arithmetic)を格納bitsに適用する。\
shiftは同じ節の`N` bitの符号付き整数に対する規則を使い、結果の格納bitsを得る。\
いずれも、得られたbitsを左operandの型で解釈して返す。

定数式にも同じbit演算を適用する。\
`&=`、`|=`、`^=`、`&^=`、`<<=`、`>>=`は、対応する二項のビット演算を使い、[複合代入](#代入評価)として評価する。
