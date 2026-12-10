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

文字列literalはdecodeしたbyte配列値を表す。

- 字句とescapeのdecodeは[字句章](./lexical.md#source形式)に従う
- 通常のsource文字とUnicode escapeはUTF-8へencodeする
  - `\xNN`と3桁octal escapeは任意の1 byteを表せる
- decode後のbyte数を`N`として、リテラルの型は`[N]u8`とする
  - 長さはUnicode scalar数や表示文字数ではない
- `""`の型は`[0]u8`とする
- decode結果が論理値と型を定め、明示した`\000`も通常の配列要素としてbyte数と型に含める
- 代入、引数、return、global初期化では通常の型同一性規則に従い、配列長と要素型の完全一致を要求する
  - 型が一致しない入力はcompile errorとなる
- 値は通常の配列と同じくcopyされ、変数へ格納した後は要素を書き換えられる
- 文字列リテラルのbyte列は静的な読み取り専用実体として配置し、storage上では論理値の直後にhidden sentinel byte `0`を1個置く
  - sentinelは配列要素ではなく、`len`、型、代入、比較には含めない
- リテラルの要素はaddressableとする
  - 例えば`&"text"[0]`はプログラム実行中有効な`*u8`を生成し、raw pointerからは論理値直後のhidden sentinelを読み取れる
  - リテラルを根とする要素への直接代入はcompile errorとする
- 文字列リテラルを変数や別のaggregateへ格納する場合は論理値だけを通常の配列値としてcopyする
  - copy後の要素は書き換えられ、copy先のstorageは通常の配列layoutに従う
- 読み取り専用の文字列storageは、完全一致またはhidden sentinelを含むsuffix一致によって共有してよい
  - 各literalは論理byte列とsentinelが一致する実体を参照し、storage共有の選択は実装裁量とする
- `len(literal)`とindexは通常の配列規則をそのまま使用する
- 静的な文字列・定数実体から得たpointerの寿命はプログラム全体とする
  - 範囲と、raw pointerを介した読み取り専用領域への書き込み禁止はプログラマーが管理する

値としての文字列とimport pathのquoted/raw string構文は同じdecoderを共有するが、import pathは有効なUTF-8でなければならない構文要素であり、`[N]u8`値ではない。

`str`は通常の識別子として宣言できる。\
文字列・slice相当の型が必要なら、pointerや配列と長さを通常のstructおよびlibraryで組み合わせる。

## User-defined operator
<!-- ond-spec-id: functions/user-defined-operators -->

- top-levelの`operator`宣言はreceiver型に属する特殊名methodとして扱い、kindとoperand数により解決する
  - 通常の関数名とmethod名はそれぞれのnamespaceで一意とする
- 宣言kind、receiverを含むoperand数、result型列は次の成立条件を満たす
  - 使用の有無によらず宣言時に検査し、不成立ならcompile errorとする
  - generic宣言も型argumentに依存しない個数・signature条件を宣言時に検査し、本体の検査時点は[generic規則](./types.md#型parameter)に従う

| kind | receiverを含むoperand数 | result型列 |
| --- | ---: | --- |
| 単項 `+`、`-` | 1 | 任意の型1個 |
| 二項 `+`、`-`、`*`、`/`、`%` | 2 | 任意の型1個 |
| `[]` | 2 | 任意の型1個 |
| `[]=` | 3 | 0個 |
| `len` | 1 | 明示した`u32`1個 |

receiverは同じpackageで宣言した名前付き型またはそのpointerとする。\
演算構文は、operandの静的型に適合するcustom operatorを先に選び、適合するcustom宣言がない場合にunderlying型が継承するbuiltin演算を適用する。\
この順序は算術、index読取り、index書込み、lenの各kindに適用する。\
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
- generic operatorは `operator (self: List[T]) [](index: u32) -> T` のように宣言する
  - receiver型引数は宣言型parameterと個数が一致するfreshで相異なる名前とし、これらがoperator内の型parameterを導入する
  - 使用時の型argumentはreceiverから決まる
- 呼出し時のreceiverだけはmethodと同様に1段の暗黙参照化または参照外しを許す
  - pointer receiverへ値を渡すにはaddressableな値が必要であり、残りのoperandは型の完全一致を要する
  - 型引数ごとに静的関数へ具体化する
