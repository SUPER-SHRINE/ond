# 静的検査
<!-- ond-spec-id: language/v1-static-checking-index -->

本書は宣言、式、文、型の静的成立条件を定義する。

## 宣言
<!-- ond-spec-id: language/v1-declarations-conditions -->

初期値がない`var`には型注釈が必要である。定数のfield・要素はaddressableであり、定数を根とする代入はcompile errorとなる。

- `VarSpec` の `IdentifierList "=" ExpressionList` は初期値から型推論する
- 関数内の `VarSpec` は右辺全体が 1 個の multi-value function call の場合、その戻り値を同数の左辺へ展開できる
- package-level `VarSpec`の初期値は[パッケージレベルの初期値の規則](./execution.md#パッケージレベルの変数の初期値)に従う
- 関数宣言の `Signature` では parameter 名を必須とする
  - 関数型の `TypeSignature` では各 parameter 名を省略しても記載してもよい
  - parameter名の解釈は[関数の宣言と型](./declarations.md#関数)に従う
  - 戻り値名の解釈は[名前付き戻り値](./declarations.md#名前付き戻り値)に従う
- 戻り値リストの構文は[宣言構文](./syntax.md#宣言)に従い、戻り値が0個の場合はarrowを省略する

## 式
<!-- ond-spec-id: language/v1-expressions-conditions -->

- `Index`の角括弧内は式として検査する。`callbacks[index]()`はindex accessで得た値を呼び出す。

### 関数呼出し
<!-- ond-spec-id: functions/static-arguments -->

calleeのsignatureに従い、各固定parameterに対してsource順に1個ずつargumentを要求する。\
argumentは対応するparameter型を型文脈とする単一値の式であり、確定した型は要求型と同一でなければならない。\
[可変長parameter](./declarations.md#可変長parameter)があるときは、固定argumentに続けて、要素型`T`の式を0個以上並べるか、末尾に1個の`s...`を置く。\
`s...`の`s`は要素型が`T`と同一のslice式とする。\
固定argumentに続く列がこれらのいずれの形にも該当しない場合、および固定signatureのargument列が固定parameterに対応しない場合はcompile errorとなる。\
組み込み呼出しのargumentは[各組み込みの規則](./builtins.md)に従う。

## 文
<!-- ond-spec-id: language/v1-statements-conditions -->

- `ForStmt` の `for Block` は無条件 loop を表す
- `IterationBlock` の対象式は配列・slice・map のいずれかを underlying 型とする単一値を生成する。配列・slice の束縛型は要素型、`u32` の順とし、map の束縛型はキー型、値型の順とする。識別子 `_` は対応する値を破棄する。ほかの識別子は本体の scope に再代入可能な局所変数を宣言する。同じ束縛列内の局所変数名は互いに異なる
- `DeferStmt`のoperandと登録動作は[defer規則](./statements.md#defer)に従う
- `ExpressionStmt`はcall expressionで構成し、それ以外の単独式はcompile errorとなる
- `TrapStmt`のoperandは[builtin trapの成立条件](./builtins.md#8-trap)に従う
- `UnsafeStmt`は通常のlexical blockを開始する。`unsafe`内だけでraw pointer操作とinline assemblyを許可する
- `AsmStmt`は`unsafe`内に置き、[inline assembly](./inline-assembly.md)の構文、名前解決、型、評価、出力代入に従う
- `for init; cond; post {}` の `init` と `post` に使えるのは `SimpleStmt` のうち `ExpressionStmt`、`Assignment`、`IncDecStmt`、`ShortVarDecl` である
  - 空欄は省略を表す
- `if init; cond {}` の `init` に使えるのも同じである
- 文法上 `Expression` は任意の式を許すが、型検査で `if` と条件付き `for` の条件は `bool` に制限する
- `switch`と`fallthrough`は[switchの成立条件](./statements.md#switch)に従う
- `break`と`continue`は現在の関数内の`for`に囲まれる位置で成立する
- multi-value function call は関数内の `VarSpec`、`Assignment`、`ShortVarDecl`、および戻り値がすべて無名の関数の `ReturnStmt` で使える
  - multi-value展開を記した位置以外は単一値の式を要求する
- map indexの読取り、2結果形式、代入の静的条件は[Map操作](./builtins.md#map操作)に従う
- assignmentの左辺は`_`、書き込み可能な変数・参照外し・成立するindex・struct fieldとする
- 代入の評価順、書込み時のbounds check、および各段階のfault動作は[実行時動作](./runtime-behavior.md#代入評価)に従う。
- compound assignmentの左辺は`_`以外の代入先1個、右辺は式1個とし、実行順は[実行時動作](./runtime-behavior.md#代入評価)に従う
  - 算術のcompound assignmentでは代入先をreceiverとして、[二項operatorの選択](./expressions.md#user-defined-operator)を適用する
  - 対応二項演算の結果型は代入先の型と完全一致することを要求する
- `++`と`--`は数値型の代入先を要求する後置statementであり、算術のcompound assignmentと同じ二項operatorの選択と結果型の条件を適用する
- 戻り値を持つ関数で本体末尾へ構文上到達できる入力はcompile errorとなる
  - `return`と`trap`は当該経路を終了し、blockは先行文から通常継続できる経路を次文へ接続する
  - 当該経路のreturn、trap、最内loopへのbreak/continue、終端loopの後の文は、その経路の到達判定へ寄与しない
  - `if`は条件が定数でもthenとelseの両経路を持ち、else省略時の経路は通常継続する
  - `switch`は各節を起点とする経路を持ち、`default`を省略した場合は後続文への経路も持つ
  - 各節の通常完了は`switch`の後続文へ、`fallthrough`は直後の節の本体へ接続する
  - 条件付きforは条件の定数真偽によらず退出経路を持つ
  - `for {}`とconditionを省略した3 clause forは、当該loopを対象とする構文上到達可能なbreakがない場合に後続文への経路を持たない
  - 内側loopを対象とするbreakは外側loopの退出経路を作らない
  - 呼出先の本体や実行時の定数真偽で構文上の経路を追加・削除しない
- role選択後の到達判定で経路に寄与しない文にも、構文・名前・型など他の成立条件を適用する
  - `asm noreturn`は後続文へ通常継続しない終端経路とする

RoleStmtの選択、block scopeと検査範囲は[role規則](./roles.md)に従う。

## 型
<!-- ond-spec-id: language/v1-types-conditions -->

- `map`は`map[K]V`の型構文でmap型を導入するcontextual keywordとし、他の位置では通常のidentifierとする。変換`as`で型に続く角括弧がindexにもなり得る場合、成立する`MapType`を先に構文解析する
- `raw`は`raw *T`の型構文でraw pointer型を導入するcontextual keywordとし、他の位置では通常のidentifierとする
- raw pointerを含む明示変換、参照外し、builtin index load/storeは`unsafe` block内に限る。raw pointer値の宣言、copy、引数渡し、返却、保存はblock外でも許可する。raw pointerの比較演算は定義しない
- builtin slice indexとslicing境界は型`u32`を要求する
- builtin index/slicingでsliceへのmanaged referenceを使うときは明示的な`*`を要求する
- `make`と`append`の形、引数型、計算範囲は[builtins](./builtins.md#5-slice組み込み)に従う
- builtin raw pointer indexは型`u32`のindexを要求する
- raw pointerを含む明示`as`変換は、`u32`と`raw *T`の間、および同じ`raw *T`をunderlying型とする型の間で成立する。これらの変換はaddressを保つ。unsuffixed integer literalは変換元文脈の`u32`として解釈する。bufferからの変換は[Buffer操作](./builtins.md#buffer操作)に従う
- builtin raw dereference/indexは`bool`、幅32bit以下の整数、`f32`、`q16`、およびそれらをunderlying型とするdefined typeに限る
- 埋め込みfieldおよびinterfaceの構成条件は[型の定義](./types.md#structの埋め込み)と[interface](./types.md#interface)に従う
- `NamedType` と `QualifiedIdent` は type 名としても value 名としても文脈で解釈する
  - package-qualified name の右辺は exported な top-level 名でなければならない

## 式の静的評価条件
<!-- ond-spec-id: expressions/static-evaluation-conditions -->

名前解決と型検査は両辺に行う。値評価および定数cast範囲検査は、[実行時の短絡評価表](./runtime-behavior.md#式の評価)に示す`&&`および`||`の値評価経路で行う。
const適格性は式全体を検査し、通常callを含むconst initializerは短絡経路によらずcompile errorとなる。

### 式の型条件
<!-- ond-spec-id: expressions/static-type-conditions -->

式の型条件を次に定める。

v1 は次の式を持つ。

- 整数、浮動小数点、`true`、`false`、`nil`、文字列、array、struct、[slice](./types.md#slice)、[map](./types.md#mapリテラル)および[関数](./expressions.md#関数リテラル)のliteral
- 関数 call、method call、配列・sliceおよび配列へのmanaged referenceのindex、raw pointer index、struct field access
- `&value`はaddressableな型`T`のstorageを対象とし、結果型を`*T`とする
  - addressableなstorageには変数、managed referenceの指し先、addressableな配列の要素とstruct fieldを含む
  - `&T{...}`では型`T`のcomposite literalを対象とし、結果型を`*T`とする
- `*p`はmanaged referenceまたは[型の条件](#型)を満たすraw pointerの参照外しとし、結果型はその参照先の型とする
- integer の単項 `+`, `-`, `^`
- 浮動小数点型、固定小数点型の単項 `+`, `-`
- integer の `+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`, `&^`, `<<`, `>>`
- 浮動小数点型の `+`, `-`, `*`, `/`
- 固定小数点型の `+`, `-`, `*`, `/`, `%`
- 固定小数点型の[ビット演算](./runtime-behavior.md#固定小数点のビット演算)と[格納bitsの再解釈](./types.md#格納bitsの再解釈)
- [比較可能型](./expressions.md#組み込み等値比較)の同じ型の二値に対する `==`, `!=`
- [文字列](./types.md#文字列型)の `+`、index、slicing
- [buffer](./builtins.md#buffer操作)のindex、長さ、確保、raw pointerへの変換
- 関数型の式と`nil`に対する[比較](./types.md#関数型)
- interface型の式と`nil`に対する[比較](./types.md#interface)
- mapのindexと[比較](./types.md#map)
- 同じ浮動小数点型または同じ固定小数点型に対する `<`, `<=`, `>`, `>=`
- integer に対する `<`, `<=`, `>`, `>=`
- `bool` に対する `!`, `&&`, `||`

operandの型が適合しない式はコンパイルエラーとする。

## Integer Constant Arithmetic
<!-- ond-spec-id: expressions/integer-constant-arithmetic -->

整数定数部分式の算術は数学的な正確値で計算する。\
中間値はsource整数型の幅とcompilerの固定幅から独立して保持する。\
literal既定型、型文脈とoperand型一致は[型規則](./types.md#型同一性)に従う。

定数のbitwise演算も[整数演算の射影とbit関数](./runtime-behavior.md#integer-arithmetic)を適用し、その演算結果を後続の定数算術の正確値として用いる。

整数literal、括弧、単項`+`/`-`と定数算術は式の正確値を計算し、次の値要求境界で検査する。\
宣言・代入・argument・return・明示cast等の値要求境界で、正確値が要求整数型の範囲に入ることを検査し、範囲外ならcompile errorを返す。\
runtime operandへ整数定数部分式を渡すときは、渡される最大の定数部分式の正確値をそのoperandの整数型に対して検査する。\
定数部分式の適格性は[constの成立条件](./declarations.md#宣言)に従い、最適化によるruntime式の定数畳み込みは値要求境界を変えない。\
定数だけで構成するbitwise式のoperandには[整数演算の射影](./runtime-behavior.md#integer-arithmetic)を適用し、runtime bitwise式へ渡す定数operandには先にこの範囲検査を適用する。\
配列lengthとindexは[配列規則](./types.md#配列とstruct)、shift countは`u32`の成立条件で検査する。\
定数shiftの実効countは左operandの幅`N`に対する`k mod N`であり、left shiftは数学的に左移動した結果を値要求境界で検査する。\
right shiftの符号規則はruntimeと同じで、zero divisionとsigned division overflowはcompile errorとなる。

| Source | 仕様から導出した結果 |
| --- | --- |
| `const X: u8 = (250 + 10) - 10` | 受理、値`250` |
| `const Y: u8 = (250 + 10) as u8` | cast位置で`260`が範囲外、compile error |
| `const Z: u8 = 250 + 10` | 宣言境界で`260`が範囲外、compile error |

```ond
const A: u8 = 1 << 8     // 実効countは0なので1
const B: u8 = 128 << 1   // 256はu8で表現できないためcompile error
const C: u8 = 250 + 10   // 260はu8で表現できないためcompile error
```

定数式としての意味は最適化の有無に依存しない。\
runtime 式を最適化で定数畳み込みする場合は、元のruntime式のwrap・fault規則を保持する。\
浮動小数点型と固定小数点型の定数算術はそれぞれ[Floating-Point Arithmetic](./runtime-behavior.md#floating-point-arithmetic)と[Fixed-Point Arithmetic](./runtime-behavior.md#fixed-point-arithmetic)に従う。\
定数式での固定小数点型のビット演算は[固定小数点のビット演算](./runtime-behavior.md#固定小数点のビット演算)に従う。
