# 式、演算、定数評価
<!-- ond-spec-id: language/v1-expressions -->

本章は式、演算子の優先順位、評価順、定数評価、文字列値を定義する。

## 構文
<!-- ond-spec-id: language/v1-expressions-grammar-reference -->

文法の定義は[構文一覧](./syntax.md#式)を参照する。

## 静的成立条件
<!-- ond-spec-id: language/v1-expressions-static-reference -->

静的成立条件の定義は[静的検査](./static-checking.md#式)を参照する。

## 式と評価順
<!-- ond-spec-id: expressions/overview-reference -->

実行時の式評価順と短絡規則は[実行時動作](./runtime-behavior.md#式の評価)を、静的な型条件は[静的検査](./static-checking.md#式の型条件)を参照する。

## 演算子の優先順位
<!-- ond-spec-id: language/v1-precedence-reference -->

優先順位の定義は[構文一覧](./syntax.md#演算子の優先順位)を参照する。

### Integer Arithmetic
<!-- ond-spec-id: language/v1-integer-arithmetic-reference -->

規則の定義は[Integer Arithmetic](./runtime-behavior.md#integer-arithmetic)を参照する。

### Integer Constant Arithmetic
<!-- ond-spec-id: language/v1-integer-constant-arithmetic-reference -->

規則の定義は[Integer Constant Arithmetic](./static-checking.md#integer-constant-arithmetic)を参照する。

### Floating-Point Arithmetic
<!-- ond-spec-id: language/v1-floating-point-arithmetic-reference -->

規則の定義は[Floating-Point Arithmetic](./runtime-behavior.md#floating-point-arithmetic)を参照する。

### Fixed-Point Arithmetic
<!-- ond-spec-id: language/v1-fixed-point-arithmetic-reference -->

規則の定義は[Fixed-Point Arithmetic](./runtime-behavior.md#fixed-point-arithmetic)を参照する。

## 組み込み等値比較
<!-- ond-spec-id: expressions/builtin-value-equality -->

同じ型の任意の二値に組み込み`==`と`!=`を適用できる型を比較可能型とする。\
比較可能型は`bool`、整数型、浮動小数点型、固定小数点型、`string`、managed reference型、比較可能な要素型を持つ配列、全fieldが比較可能なstruct、およびこれらをunderlying型とするdefined typeで構成する。

配列とstructの組み込み等値比較は、[型が同一](./types.md#型同一性)で比較可能なoperandを2個取り、`bool`を返す。\
長さ0の配列にも要素型の条件を適用する。\
structのfieldには埋め込みfieldと非公開fieldを含め、比較式の所属packageによらず同じfield集合を用いる。

両operandを[式の評価順](./runtime-behavior.md#式の評価)に従って一度ずつ評価する。\
`==`は、配列なら全index、structなら全fieldについて対応する値を同じ規則で比較し、すべて等しいときに`true`を返す。\
比較する要素またはfieldが0個の場合も`true`となり、`!=`は`==`の結果を反転する。\
末端の値には各型の組み込み`==`を適用する。\
[定数式](./declarations.md#宣言)の集約値にも同じ規則を適用し、literalで省略された要素とfieldにはそれぞれの型のzero valueを用いる。

## 文字列リテラル
<!-- ond-spec-id: literals/strings -->

文字列literalは[字句規則](./lexical.md#source形式)に従い、decode後のbyte列を持つ`string`型の定数値を生成する。通常のsource文字とUnicode escapeはUTF-8へencodeし、`\xNN`と3桁octal escapeは任意の1 byteを表す。明示したNULはbyte列に含める。空literal `""` はzero valueを表す。

文字列値の操作は[文字列型](./types.md#文字列型)で定める。import pathに使うquoted/raw string構文は同じdecode規則に従い、有効なUTF-8を要求する。

## 関数リテラル
<!-- ond-spec-id: expressions/function-literals -->

`func`に通常の[関数signature](./declarations.md#関数)とblockを続ける関数literalは、そのsignatureの関数値を生成する。例えば`func(x: u32) -> u32 { return x + 1 }(2)`と`(func(x: u32) -> u32 { return x + 1 })(2)`はいずれも関数literalをcalleeとするcallである。

- parameterは関数literal本体のblock scopeに束縛し、通常の関数parameterと同様に再代入可能とする。
- 本体の識別子は[字句scope](./names-and-scopes.md#scopeとshadowing)で解決する。外側の関数の局所変数、parameter、receiverまたは名前付き戻り値を参照すると、そのbindingの値をcaptureする。局所定数とpackage宣言の参照には通常の名前解決と評価を適用する。
- 関数literalを評価するたびに、その時点の各capture値を通常の値copyで保持する。入れ子の関数literalがさらに外側のbindingを参照する場合、内側の生成に必要な値は中間の関数literalを通して同じ規則で保持する。
- captureしたbindingを根とする書込みとaddress取得はcompile errorとする。captureしたmanaged referenceの参照外しやsliceの要素操作には各型の規則を適用する。例えば外側で`p := &x`とし、関数literal内で`*p`を操作すれば、元の`x`のstorageを共有できる。
- `return`は関数literal自身を終了し、`break`と`continue`の対象はその本体の内側で探索する。`unsafe`の適用範囲も関数literalの本体で開始し直す。

## User-defined operator
<!-- ond-spec-id: functions/user-defined-operators -->

top-levelの`operator`宣言はreceiver型に属し、通常の関数名とmethod名はそれぞれのnamespaceで一意とする。\
宣言kind、receiverを含むoperand数、result型列は次の成立条件を満たす。\
使用の有無によらず宣言時に検査し、不成立ならcompile errorとする。

| kind | receiverを含むoperand数 | result型列 |
| --- | ---: | --- |
| 単項 `+`、`-` | 1 | 任意の型1個 |
| 二項 `+`、`-`、`*`、`/`、`%` | 2 | 任意の型1個 |

receiverは同じpackageで宣言した名前付き型またはそのpointerとする。\
宣言の一意性は、単項ではreceiver基底型とoperator kind、二項ではreceiver基底型、operator kind、右parameterの型の組で判定する。\
receiverの値型とpointer型は同じ基底型を使う。\
単項と二項は別の宣言とし、二項の右parameter型は[型同一性](./types.md#型同一性)で比較する。

単項ではoperandをreceiverとし、対応するcustom候補があれば選び、候補がなければunderlying型が継承するbuiltin演算を適用する。

二項の候補は左operandだけをreceiverとして求め、operator kind、operand数、receiverの静的型と許される調整で絞る。\
左operandが未確定のliteralまたはliteralだけからなる式で、型確定済みの右operandが数値型または文字列型を持つ場合は、その型を左operandの文脈とする。\
右operandが型確定済みなら、右parameter型が完全一致するcustom候補を選ぶ。\
一致する候補がなければunderlying型が継承するbuiltin演算を適用する。\
変数、型付き定数、call結果、明示変換、および型確定済みの値や演算固有条件によって型が定まる通常の演算結果は、候補の選択前に通常の型規則で型を決める。\
右operandが未確定のliteralまたはliteralだけからなる式で、receiverに適合する候補が1件なら、その右parameter型で通常の文脈型付けを行う。\
receiverに適合する候補が複数ある場合は、それぞれの右parameter型を文脈として伝播し、各literalの種類に対応する型を持つ候補を残す。\
整数literalには数値型、小数literalには浮動小数点型または固定小数点型、`nil`にはmanaged pointer型、関数型、interface型またはmap型が対応する。\
shiftの右operandにはshift固有の型を使う。\
値の範囲、式の演算結果および要求result型は候補の絞り込みに使わない。\
該当する候補が1件ならその右parameter型で右operandを型検査し、複数なら曖昧な演算としてcompile errorとする。\
該当する候補が0件ならbuiltin演算の型規則を適用する。\
型文脈のない未確定literalには[既定型](./types.md#型同一性)を適用する。\
選択済みの候補への型不適合、[値要求境界](#integer-constant-arithmetic)での範囲外、要求result型との不一致はcompile errorとなる。\
要求result型からだけ得られる左operand型は、builtin演算の型検査に用いる。

custom operatorの起動は通常の関数呼出しとして評価する。[const適格性](./declarations.md#宣言)も通常の関数呼出しと同じ規則に従う。

- operatorはimport aliasを介した明示参照なしに解決候補となる
- operator候補はreceiver基底の名前付き型を宣言したpackageだけから選ぶ
  - 呼出し元fileがそのpackageを直接importしているか、別package経由で値を得たか、import aliasを使うかには依存しない
- 呼出し時のreceiverだけはmethodと同様に1段の暗黙参照化または参照外しを許す
  - pointer receiverへ値を渡すにはaddressableな値が必要であり、残りのoperandは型の完全一致を要する
