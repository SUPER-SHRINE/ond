# 宣言と関数
<!-- ond-spec-id: language/v1-declarations -->

本章は宣言、関数、call、const適格性を定義する。

## 構文
<!-- ond-spec-id: language/v1-declarations-grammar-reference -->

文法の定義は[構文一覧](./syntax.md#宣言)を参照する。

## 静的成立条件
<!-- ond-spec-id: language/v1-declarations-static-reference -->

静的成立条件の定義は[静的検査](./static-checking.md#宣言)を参照する。

## 宣言
<!-- ond-spec-id: language/declarations -->

再代入可能な束縛は `var`、定数は `const` で宣言する。

静的成立条件は[静的検査](./static-checking.md#宣言)に従い、zero value初期化と値copyは[実行時動作](./runtime-behavior.md#宣言値の初期化とcopy)に従う。

package-level `var`は[初期値の成立条件と評価規則](./execution.md#パッケージレベルの変数の初期値)に従う。

```ond
var count: i32 = 0
var limit = 10
const Width: u32 = 320
```

- 初期値がある宣言では型注釈を省略できる
- 推論する型は宣言時の初期値だけから決める
- `const` にはコンパイル時に評価できる初期値が必要である
- 定数として許可する値は数値型の値、`bool`、`string`、全要素が定数である配列・struct、空slice literal `[]T{}`、および型が明示された `nil` とする
  - defined type にも underlying type の同じ規則を適用する
- 配列・struct の定数では入れ子の要素にも同じ条件を適用し、省略された要素は指定された要素型の zero value とする
- 空slice literal `[]T{}`はzero slice値を定数として生成する。要素を持つslice literalと`make`、`append`は定数値を生成しない
  - 型付き aggregate 内の `nil` は field・要素型を型文脈として使用できる
- 定数の field・index 参照も compile-time に評価できる
  - 定数値をoperandとする演算・変換・field/index参照と、定数配列または定数文字列を引数とする組み込み`len`のcallから定数式を構成する。call式のconst適格性はこの組み込み`len`に限る
  - 通常call、allocation、外部memory read、非`nil`のpointer、function、interfaceおよびmap値を含むconst initializerはcompile errorとなる
- 定数の文字列operand 2個による組み込み`+`は、[連結規則](./types.md#文字列型)で得た`string`値を定数として生成する
- `:=` は関数内でのみ使える `var` 宣言の短縮形とする
- `:=` の左辺には未宣言の名前が少なくとも 1 個必要である
  - 既存の名前には代入する
- 再代入には `=`、または対応する二項演算と代入をまとめた `+=`、`-=`、`*=`、`/=`、`%=`、`&=`、`|=`、`^=`、`&^=`、`<<=`、`>>=` を使う
- `x op= y`の成立条件と評価順は[代入先ごとの規則](./statements.md#静的成立条件)に従う
- `x++` と `x--` はそれぞれ `x += 1` と `x -= 1` に相当する後置 statement であり、整数型、浮動小数点型、固定小数点型に使える
  - statementとして実行する

```ond
value := 79
a, b := pair()
a, b = pair()
```

## 関数
<!-- ond-spec-id: functions/declarations-and-calls -->

関数の実行時call動作は[実行時動作](./runtime-behavior.md#関数呼出し)を参照する。

関数はトップレベルで宣言する。

```ond
func split(ptr: *u8, length: i32) -> (*u8, i32) {
    return ptr, length
}
```

- 戻り値は固定個数で、0 個、1 個、または複数個を指定できる
- 複数の戻り値は関数のreturnとcall結果の値列として扱う
- `return` の値の個数と型は関数宣言に一致しなければならない
- 複数の戻り値は同数の左辺へ宣言または代入できる

関数型はparameter型列、戻り値型列、および可変長parameterの有無を含む。

```ond
var callback: func(i32) -> i32 = update
var namedCallback: func(value: i32) -> i32 = update
```

- トップレベル関数名は、その関数と同じ signature の 関数値として使える
- 関数宣言は各parameterの名前を持ち、関数型は各parameter名を省略または説明用として記載できる
  - bindingは関数宣言のparameterが導入する
- 関数型の同一性は[型同一性](./types.md#型同一性)に従う
  - 上記の `callback` と `namedCallback` は同じ型である
- 戻り値がない型は arrow を省略し、複数戻り値は `-> (R1, R2)` と書く
- assignment と引数渡しでは signature が完全に一致しなければならない

### 名前付き戻り値
<!-- ond-spec-id: functions/named-results -->

括弧付きの戻り値リストでは、各位置を型だけ、または `name: Type` で指定する。\
例えば、名前付きと無名を混在させる場合は `-> (value: u32, bool)`、名前付きが1個の場合は `-> (value: u32)` と書く。

本体を持つsignatureで指定した戻り値名は、対応する戻り値型の書込み可能な局所変数を導入する。\
その変数は呼出しごとに、関数本体の実行に先立って宣言型のzero valueで初期化される。\
名前の成立条件と使用の判定は[scopeとshadowing](./names-and-scopes.md#scopeとshadowing)と[宣言の使用](./names-and-scopes.md#宣言の使用)、返却時の読取りは[return](./statements.md#return)に従う。

関数型とinterfaceのmethod要件に書く戻り値名は説明用とし、本体のbindingを導入しない。\
戻り値の個数と各位置の型を[関数型の同一性](./types.md#型同一性)と[targetの戻り値ABI](../../targets/kagura-v1/abi.md#5-return-values)に用いる。

### 可変長parameter
<!-- ond-spec-id: functions/variadic-parameters -->

名前付き関数、method、[関数literal](./expressions.md#関数リテラル)は、末尾のparameterを`values: ...T`として宣言できる。\
関数型と[interfaceのmethod要件](./types.md#interface)では、対応するparameterを`...T`または`values: ...T`と書く。\
このparameterがあるsignatureを可変長とし、その末尾のparameter型と本体でのbindingの型を`[]T`とする。\
先行するparameterは固定parameterとし、可変長parameterを持たないsignatureではすべてのparameterが固定となる。\
各callの引数は[静的引数検査](./static-checking.md#関数呼出し)に従い、末尾の値は[実行時の受渡し規則](./runtime-behavior.md#関数呼出し)で構成する。

## 構文と静的条件の対応
<!-- ond-spec-id: syntax/grammar-notes -->

構文は[構文一覧](./syntax.md)、静的成立条件は[静的検査](./static-checking.md)を定義元とする。\
文法に合致した入力にも名前、型、値範囲、位置条件を適用し、不成立ならcompile errorとなる。

## 診断と成功結果
<!-- ond-spec-id: language/v1-diagnostics -->

[roleの検査範囲](./roles.md#検査範囲とimport)に従ってsourceの名前、型、定数値、構文の成立条件を満たすprojectに対して成功結果を返す。\
sourceの不成立はsource位置付きのcompile errorとなり、独立した後続エラーも収集する。\
失敗した宣言名への依存だけで生じる派生診断は元の原因に対応づける。\
成功結果は[role選択と検査範囲](./roles.md#検査範囲とimport)に従って対象となる全宣言の意味検査を完了した全体を表し、失敗したprojectはerrorを返す。\
source位置はUTF-8 byte範囲に対応づけ、表示位置は当該fileのline/columnで示す。
