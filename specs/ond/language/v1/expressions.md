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

- top-levelの`operator`宣言はreceiver型に属する特殊名methodとして扱い、kindとoperand数により解決する
  - 通常の関数名とmethod名はそれぞれのnamespaceで一意とする
- 宣言kind、receiverを含むoperand数、result型列は次の成立条件を満たす
  - 使用の有無によらず宣言時に検査し、不成立ならcompile errorとする

| kind | receiverを含むoperand数 | result型列 |
| --- | ---: | --- |
| 単項 `+`、`-` | 1 | 任意の型1個 |
| 二項 `+`、`-`、`*`、`/`、`%` | 2 | 任意の型1個 |
| `[]` | 2 | 任意の型1個 |
| `[]=` | 3 | 0個 |
| `len` | 1 | 明示した`u32`1個 |

receiverは同じpackageで宣言した名前付き型またはそのpointerとする。\
演算構文は、operandの静的型に適合するcustom operatorを先に選び、適合するcustom宣言がない場合にunderlying型が継承するbuiltin演算を適用する。\
この順序は算術、index読取り、index書込み、lenの各kindに適用する。[Map操作](./builtins.md#map操作)に示す組み込み操作は同節の規則で解決する。\
receiverの調整は下記method同等の1段規則、残りのoperandは型の完全一致を成立条件とする。\
index式を含むoperandの変数、型付き定数、call結果、明示変換、および既に型が確定した値や演算固有条件から定まる通常の演算結果型を、custom候補の選択前に通常の型規則で決める。\
残る未確定のliteralとliteralからなる式には、custom候補の対応parameter型の文脈で通常の型検査を適用し、整数定数には[値要求境界](#integer-constant-arithmetic)で範囲を検査する。\
対応する文脈を得ない未確定のliteralには[既定型](./types.md#型同一性)を適用する。\
同じindex式のread/writeに異なるparameter型の文脈が必要で、式内から型が確定しない場合はcompile errorとする。\
文脈に対する型不適合と範囲外はcompile errorとなる。\
receiver、kind、operand数と他の型で定まるcustom候補のliteral型・範囲または結果型が不成立なら、その候補のerrorとしてcompileを失敗させる。\
要求result型は候補選択に用いず、選んだcustom宣言のresult型を通常の要求型と照合し、不一致ならcompile errorとなる。

`[]`が返すpointerへの後続selectorは、通常のpointer field access規則に従う。\
operator index結果を直接address取得する`&collection[index]`はcompile errorとなる。\
custom operatorの起動は通常の関数呼出しとして評価し、custom lenを含め[通常callのconst適格性](./declarations.md#宣言)を適用する。\
custom indexの代入とcompound assignmentは[代入規則](./statements.md#静的成立条件)に従う。

- 同じreceiver基底型ではoperator kindとoperand数が同じ宣言を重複できない
  - 重複判定はreceiver基底型、kindとoperand数を使い、単項と二項、`[]`と`[]=`を区別する
  - operator は import alias を介した明示参照なしに解決候補となる
- operator候補はreceiver基底の名前付き型を宣言したpackageだけから選ぶ
  - 呼出し元fileがそのpackageを直接importしているか、別package経由で値を得たか、import aliasを使うかには依存しない
- 呼出し時のreceiverだけはmethodと同様に1段の暗黙参照化または参照外しを許す
  - pointer receiverへ値を渡すにはaddressableな値が必要であり、残りのoperandは型の完全一致を要する
