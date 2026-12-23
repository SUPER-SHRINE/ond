# 型と値構造
<!-- ond-spec-id: language/v1-types -->

本章は型、型同一性、pointer、array、struct、method、interfaceを定義する。

## 構文
<!-- ond-spec-id: language/v1-types-grammar-reference -->

文法の定義は[構文一覧](./syntax.md#型)を参照する。

## 静的成立条件
<!-- ond-spec-id: language/v1-types-static-reference -->

静的成立条件の定義は[静的検査](./static-checking.md#型)を参照する。

## 型
<!-- ond-spec-id: type-system/types -->

v1の型は以下の組み込み型と構成型である。

| 整数型 | bit幅 | 値の範囲 |
| --- | ---: | --- |
| `u8` | 8 | 0〜255 |
| `i8` | 8 | -128〜127 |
| `u16` | 16 | 0〜65535 |
| `i16` | 16 | -32768〜32767 |
| `u32` | 32 | 0〜4294967295 |
| `i32` | 32 | -2147483648〜2147483647 |
| `u64` | 64 | 0〜18446744073709551615 |
| `i64` | 64 | -9223372036854775808〜9223372036854775807 |

| 固定小数点型 | 格納幅 N | 小数部 F | 符号bitを含む整数部 |
| --- | ---: | ---: | ---: |
| `q16` | 32 | 16 | 16 |
| `q32` | 64 | 32 | 32 |

固定小数点型の格納bitsをN bitのtwo's-complement整数Aとして解釈し、値をA × 2^-Fとする。\
Aの範囲は-2^(N-1)から2^(N-1)-1までであり、最小刻みは2^-Fとなる。

ほかの組み込み型と構成型を次に示す。

- 浮動小数点型 `f32`、`f64`
- `bool`
- managed reference `*T`、raw pointer `raw *T`
- `string`、`buffer`
- `func(T1, T2) -> R`
- `[N]T`
- `[]T`
- `map[K]V`
- `struct`
- `interface`

関数が値を返さない場合はarrowと戻り値型を書かない。\
空の戻り値リスト`-> ()`は関数宣言・関数型ともcompile errorとなる。

- `type Name T`は、underlying typeを`T`とする宣言固有のdefined typeを導入する
- defined type は、同じ underlying type を持つ他の型とも異なる型である
- defined typeはunderlying typeのzero valueとmemory layoutを引き継ぐ
  - 演算は[custom優先・builtin継承の解決規則](./expressions.md#user-defined-operator)に従う
- assignment、argument、returnは要求型との同一性を成立条件とする
  - defined typeとunderlying typeの値を渡す場合もこの条件で検査する
- direct recursive type は compile error とし、pointer、slice、またはmapを介した recursive type は許可する
- struct field の先頭が ASCII 大文字なら他 package から参照でき、それ以外は宣言 package 内だけから参照できる

### 型同一性
<!-- ond-spec-id: type-system/type-identity -->

- 型の同一性は以下の宣言identityと構造により定まる
- defined typeは各宣言に固有の型であり、構造が一致しても別の宣言の型とは同一にならない
- 無名のstruct型はfieldの個数・順序・名前・型・埋め込みの有無が一致する場合に同一となる
  - 非公開fieldの名前には宣言packageの同一性も含める
  - 公開fieldの名前はpackageに依存しない
- 配列型は長さと要素型、slice型は要素型、managed reference型とraw pointer型はそれぞれ同じconstructorを用い、かつ参照先の型が一致する場合に同一となる
  - 推論長配列も長さ確定後は同じ規則を使う
- 関数型はparameter型の列、戻り値型の列、[可変長parameter](./declarations.md#可変長parameter)の有無がすべて一致するときに同一となる
- 無名のinterface型の同一性は[interfaceのmethod集合](#interface)のkeyと対応するsignatureで定まる
- map型はkey型とvalue型がそれぞれ同一のときに同一となる
- 構成型の比較ではdefined typeの区別を維持する
  - 比較する各構成型に宣言固有identityを適用する

[字句章](./lexical.md#source形式)の整数リテラルの既定型は `i32`、浮動小数点リテラルの既定型は `f32` とする。\
宣言、代入、引数、戻り値、または演算の要求型が数値型なら、型が未確定の整数リテラルをその型で評価する。\
型が未確定の浮動小数点リテラルには、同じ文脈が与える浮動小数点型または固定小数点型を使う。

`value as T`の直接のoperandが未確定の数値リテラルで、変換先が浮動小数点型または固定小数点型なら、その型をリテラルの文脈とする。\
リテラルだけを囲む括弧にも同じ文脈が届く。\
固定小数点型の文脈では、リテラルだけを括弧で囲むか単項`+`、`-`で修飾する式を、符号を反映した正確なリテラル値として一度量子化する。\
例えば `(-32768.0) as q16` はq16の最小値になり、`-32768.0 as q16` はpostfixの変換が先にかかるため正の32768で範囲外となる。\
例えば `0.1 as f64` は十進の正確値1/10を一度だけbinary64へ丸める。\
型の確定した変数、定数、変換結果をoperandとするときは、その型が表す値から下記の変換を行う。

整数型の要求境界では[整数定数の範囲検査](./static-checking.md#integer-constant-arithmetic)を適用する。\
浮動小数点型のリテラルは[浮動小数点規則](./runtime-behavior.md#floating-point-arithmetic)、固定小数点型のリテラルは[固定小数点規則](./runtime-behavior.md#fixed-point-arithmetic)に従う。

型変換は `value as T` と書く。\
変換先がinterfaceのときは[interfaceへの変換](#interfaceへの変換)に従う。\
`string`と`[]u8`の間には[文字列型の明示変換](#文字列型)を適用する。\
それ以外の変換では、対象となる型の最外層がdefined typeである間は、その型宣言のunderlying typeを辿る。\
変換元と変換先で得た型が上記の同一性を満たす場合は明示変換が成立し、変換先の型で変換元と同じ値を得る。\
この変換はスカラー値の格納bitsを保ち、配列の要素とstructのfieldの値を変換結果へコピーする。\
この条件は異なるpackageで宣言した型にも適用する。構成型に含まれるdefined typeの宣言identityと非公開fieldの所属packageは、型同一性の比較に含める。\
raw pointer型が関わる変換には[unsafeと変換の条件](./static-checking.md#型)を適用する。

異なる数値型（整数、浮動小数点、固定小数点）の間は明示変換で変換する。

評価される定数変換の結果を表現できない場合はコンパイルエラーとする。\
短絡評価により値が評価されない部分では、定数変換の範囲検査も省略する。\
名前解決と型検査は両辺について行う。\
実行時の整数間変換は、source型の幅と符号で解釈した数学的整数値vに対し、変換先の幅Mのbit patternをv mod 2^M（0以上2^M未満）とする。\
結果値はこのbit patternを変換先型の符号で解釈し、[整数表現](./runtime-behavior.md#integer-arithmetic)に従う。\
整数間以外の数値変換には次の規則を適用する。\
異なるunderlying型を持つ数値defined type間の変換には、sourceと変換先のunderlying型の規則を適用する。

| 変換先 | source値 | 結果と成立条件 |
| --- | --- | --- |
| 整数型 | 有限値 | 値を0方向へ切り捨て、その整数が変換先型の範囲内なら受理 |
| 固定小数点型 | 有限値 | [変換先の量子化](./runtime-behavior.md#fixed-point-arithmetic)を適用し、丸めた格納整数が変換先型の範囲内なら受理 |
| 浮動小数点型 | 有限値 | [変換先のR](./runtime-behavior.md#floating-point-arithmetic)を1回適用し、有限値なら受理 |
| 浮動小数点型 | InfまたはNaN | 同符号のInf、または変換先のcanonical quiet NaN |
| 整数型または固定小数点型 | InfまたはNaN | 不成立 |

浮動小数点型への変換では、浮動小数点のzeroとzeroへ丸められる値の符号を保持する。\
整数または固定小数点のzeroは+0へ変換する。\
成立しない変換は、定数評価ではcompile error、実行時には[変換fault](../../targets/kagura-v1/machine.md#faultと観測結果)となる。

Kagura target における型のサイズ、alignment、zero value は [Ond for Kagura Machine Profile v1](../../targets/kagura-v1/machine.md) に従う。

### 格納bitsの再解釈
<!-- ond-spec-id: type-system/fixed-point-bit-reinterpretation -->

`value as bits T`では、変換元と変換先の最外層のdefined typeを型同一性の節と同様に辿り、次のいずれかの組に対応することを要求する。\
各組は双方向に適用でき、組に対応しない変換はcompile errorとなる。

| 固定小数点型 | 整数型 |
| --- | --- |
| `q16` | `u32`、`i32` |
| `q32` | `u64`、`i64` |

operandの型は通常のリテラルの既定型を含む元の式の型規則で定める。\
変換先の型はoperandの型文脈を与えない。\
operandを一度評価し、[整数定数の範囲検査](./static-checking.md#integer-constant-arithmetic)を含むoperandの値の成立条件を適用する。\
得た値の格納bitsを`T`の[固定小数点表現](#型)または[整数表現](./runtime-behavior.md#integer-arithmetic)で解釈し、`T`型の結果を返す。\
再解釈は結果の範囲検査や丸めを伴わず、`unsafe`の内外で成立する。\
定数式でも同じ規則を適用し、短絡時の名前解決、型検査と値評価は[静的評価条件](./static-checking.md#式の静的評価条件)に従う。

### 狭い整数とf32の実行時往復変換
<!-- ond-spec-id: type-system/narrow-f32-roundtrip -->

Ond Language v1とKagura v1の組み合わせで、[`ond compile`](../../build/commands.md#ond-compile)は次の条件をすべて満たす実行時の往復変換を省く。

- 変換元と最終変換先は同一の組み込み型`T`であり、`T`は`u8`、`i8`、`u16`、`i16`のいずれか
- 最終変換の入力は、`T`の値を組み込み型`f32`へ変換した直接の結果

例えば`(value as f32) as T`で`value`が条件を満たす型の実行時の値の場合、最終変換の結果は元の`value`である。\
この4型の全値はbinary32で正確に表現でき、最終変換で元の値に戻る。\
最初の変換結果を他の処理が参照する場合は、それらの参照に対してその変換を保持する。\
参照が残らない場合は、最初の変換も省く。

入力を生成する処理の評価回数、順序、副作用と、[型同一性および定数変換の診断](#型同一性)を維持する。\
変換を省いた場合のstack容量とfaultの観測は[Kagura ABIのStack Overflow](../../targets/kagura-v1/abi.md#7-stack-overflow)に従う。

## 文字列型
<!-- ond-spec-id: type-system/strings -->

`string`は`u8`の並びを保持する値である。byte列は変更できず、zero valueは空列とする。論理長を超える終端byteを付加しない。格納表現は[targetのdata layout](../../targets/kagura-v1/machine.md#5-data-layout)に従う。

- `s[i]`は`i: u32`について`i < len(s)`を成立条件とし、位置`i`のbyteを`u8`値として返す。結果への代入またはaddress取得はcompile errorとなる。
- [式文法の`Slice`規則](./syntax.md#式)に従う`s[lo:hi]`の境界式の型は`u32`とする。`lo <= hi <= len(s)`を成立条件とし、元のstorageを共有し、`s`と同じ型の値を生成する。結果の開始位置は元の開始位置に`lo`を加えた位置、長さは`hi - lo`とする。
- indexと範囲境界は数学的整数で検査する。不成立が静的に決まる場合はcompile error、実行時に初めて決まる場合は[bounds fault](./execution.md#メモリ管理)となる。
- 連結と比較のoperandは、同じ`string`型または同じ`string`をunderlyingとするdefined typeで揃える。
- `==`は両値の長さと各位置のbyteがすべて一致すれば`true`を返す。`!=`はその否定とする。
- `a + b`は`a`のbyte列に`b`のbyte列を続けた、operandと同じ型の値を返す。concat後の長さは`u32`の範囲内を成立条件とし、不成立が定数評価で決まればcompile error、実行時に決まればtrapとする。
- `s as []u8`は`s`のbyte列を新しい書込み可能なbacking storageへcopyする。結果のlengthとcapacityは`len(s)`とし、長さ0の結果はzero slice値とする。
- `b as string`は`b: []u8`の現在のviewのbyte列を独立した文字列値へcopyする。要素の読取り範囲は`len(b)`とし、capacity分の余りは読み取らない。長さ0の結果は空文字列値とする。
- 各操作のoperandは[式の評価順](./runtime-behavior.md#式の評価)に従い一度ずつ評価する。storageを確保する操作は、確保に失敗すればtrapで停止する。

## 関数型
<!-- ond-spec-id: type-system/function-values -->

関数値は、呼び出す関数とそのcapture環境を保持する。関数型のzero valueは`nil`とする。関数型の値に対し`== nil`と`!= nil`、およびそのoperandを逆に置いた比較が成立する。`==`は関数値が`nil`であるときだけ`true`となり、`!=`はその否定とする。比較相手が`nil` literalであることを成立条件とする。callの動作は[関数呼出し](./runtime-behavior.md#関数呼出し)に従う。

## `nil`とpointer
<!-- ond-spec-id: type-system/nil-and-pointers -->

`*T`は型`T`のstorageを指すmanaged referenceであり、`raw *T`は型`T`のaccessに使うバスaddressを保持するraw pointerである。\
managed referenceが関わる明示変換は、両型のunderlying typeが同じ`*T`である場合に成立する。\
raw pointerの操作と変換は[静的成立条件](./static-checking.md#型)に従う。

`nil`はmanaged reference型、関数型、interface型、map型のzero valueを表す。\
代入、引数、return、比較などで対応する型文脈を必要とし、型文脈を得ない入力はcompile errorとなる。

managed referenceの操作の[成立条件](./static-checking.md#式の型条件)と[実行時動作](./runtime-behavior.md#managed-reference)を適用する。\
Kaguraで使う値の表現は[targetのData Layout](../../targets/kagura-v1/machine.md#5-data-layout)に従う。

## Buffer
<!-- ond-spec-id: type-system/buffers -->

`buffer`は、固定長で連続した書き込み可能なバイト領域を参照する値である。\
zero valueは領域を持たず、正の長さで確保した値は使用中と解放済みの状態を持つ。\
値コピーは同じ領域と状態を共有し、書き込みと解放はすべてのコピーから観測できる。

生成、解放、長さ、バイトアクセス、raw pointer変換は[Buffer操作](./builtins.md#buffer操作)で定める。\
値を保持する変数やfieldのアドレスは[managed reference](./runtime-behavior.md#managed-reference)の規則で取得する。\
到達可能性とバイト領域の生存期間は[メモリ管理](./execution.md#メモリ管理)に従う。

## Slice
<!-- ond-spec-id: type-system/slices -->

`[]T`は型`T`の要素を参照する可変長slice型である。\
同じ要素型を持つslice型は同一であり、slice値は`T`の要素を保持するbacking storageのbase、view開始要素index、length、capacityの4個の`u32`値で表す。\
`base`はbacking storageのpayload先頭address、`start`はpayload内の要素index、`len`はviewの要素数、`cap`はview開始位置から利用可能な要素数とする。

- zero slice値は4 wordすべて0であり、length 0、capacity 0を持つ
- `[]T{}`はlength 0、capacity 0のzero slice値を生成する
- populated slice literal `[]T{v0, ...}`は指定要素をsource順に評価した後、新しいbacking storageを確保して値を書き込む。lengthとcapacityは要素数とする
- slice literalの要素はkeyを持たない形式に限る
- slice literalから得た要素addressはそのliteralが生成したbacking storageを指し、slice値の後続更新で別のstorageへ移っても保持される
- slice値にnil値はなく、sliceの等値演算は定義しない
- [式文法の`Slice`規則](./syntax.md#式)に従う`s[lo:hi]`はslice `s`のviewを作る
- slicingでは`0 <= lo <= hi <= len(s)`を要求し、結果のbaseは`s`と同じ、startは`s.start + lo`、lenとcapは`hi - lo`とする
- sliceのindexとslicingはviewの範囲規則に従う
- `s[i]`は`0 <= i < len(s)`を満たす要素へのaddressable accessとする
- `&s[i]`はその時点のbacking storage中の要素を指し、appendがslice値を別のstorageへ移った後も保持される
- sliceを介したindexとsliceの範囲検査は静的に決まる不成立をcompile errorとし、実行時に決まる不成立を回復不能なtrapとする
- builtin slice indexまたはslicingをsliceへのmanaged referenceに適用する場合は、`(*p)[i]`または`(*p)[lo:hi]`のように明示的に参照外しする

## Map
<!-- ond-spec-id: type-system/maps -->

`map[K]V`は型`K`のkeyと型`V`のvalueを対応づける。\
mapの値copyは同じ対応関係を参照する。copyのいずれかを使った登録・更新・削除は、残りのcopyからも観測できる。\
map型が持つ比較は、同じ型を文脈とする`nil` literalとの`==`、`!=`およびそれらの逆順である。`==`はmap値が`nil`の場合にtrueを返し、`!=`はその否定を返す。\
mapのリテラルは[Mapリテラル](#mapリテラル)、組み込みの生成、読取り、更新、削除、要素数は[Map操作](./builtins.md#map操作)に従う。

### Mapリテラル
<!-- ond-spec-id: type-system/map-literals -->

underlying型が`map[K]V`である型`M`を[CompositeLit](./syntax.md#式)の型に指定すると、型`M`のmap値を生成する。\
要素を持つ場合は各要素を`key: value`で記述し、各式に[mapの書込み](./builtins.md#map操作)と同じ型文脈と型の同一性条件を適用する。\
入れ子のリテラルも、各リテラルの型を明示する。

2つのkey式がともに[定数式](./declarations.md#宣言)であり、型`K`の値として[キー照合](#keyの型と照合)で一致する場合はcompile errorとする。\
要素の他のkey式やvalue式が実行時に値を生じる場合にも、この条件を適用する。\
mapリテラル自体の値は、[定数値](./declarations.md#宣言)の成立条件を満たさない。

要素数を`N`とし、`N`が`u32`で表現できない場合はcompile errorとする。\
各評価では[make(M, N)](./builtins.md#map操作)と同じ規則で独立した空の非nil mapを生成する。\
次に要素をsource順に処理し、各要素のkey、valueをこの順に一度ずつ評価した直後、そのmapに[書込み](./builtins.md#map操作)を行う。\
実行時に複数のkeyが一致する場合も各評価と書込みを行うため、最後に書き込まれた値が残る。\
全要素の処理が完了すると生成したmapを返し、確保と書込みの失敗には参照先のtrap規則を適用する。

### Keyの型と照合
<!-- ond-spec-id: type-system/map-key-matching -->

key型`K`には[比較可能型](./expressions.md#組み込み等値比較)を指定する。\
value型`V`には任意の成立する型を指定できる。

keyを照合するときは`K`の組み込み`==`を使う。浮動小数点の`+0`と`-0`は同じkeyとして扱い、NaNは自分自身を含むどの値とも一致しない。\
hashを使う実装は、組み込み`==`で等しい値に同じhashを割り当て、同じhashを持つ値を組み込み`==`で照合する。\
集約値のhashの入力は、配列ならindex、structなら宣言順のfieldを再帰的にたどった末端の値とする。\
末端にある文字列はbyte列、managed referenceはbaseとoffset、浮動小数点の`+0`と`-0`は同じzero valueを使う。\
hash値と探索・格納方式は実装裁量とする。

## 配列とstruct
<!-- ond-spec-id: type-system/arrays-and-structs -->

- `[N]T` は長さ `N` の固定長配列である
- 固定長配列と推論長配列に共通して、長さ `N` は整数で `0 <= N <= 2^32-1` とする
  - 配列要素の有効な index は `0 <= index < N` とする
  - `N = 0` の配列に有効な index はない
- Kagura targetの配列型とstruct型のsize上限、適用箇所、paddingとゼロサイズの扱いは[Data Layout](../../targets/kagura-v1/machine.md#5-data-layout)に従う
- 配列の長さはコンパイル時定数でなければならない
- 配列のindex演算は以下のaccess規則に従う
- builtin配列アクセスは`array[index]`とする
- index は integer でなければならない
- 配列長取得は[builtin len](./builtins.md#41-配列に対する-len)に従う
- 定数 index が `0 <= index < N` を満たさない場合はコンパイルエラーとする
- 実行時に決まる index には bounds check を生成し、範囲外なら回復不能なtrapで停止する
  - 計算済みindexをその型の幅と符号で判定し、範囲内と確認した後でaddress計算に用いる
- 配列読取り、address取得と代入のbounds check時点は[評価と代入の順序](./statements.md#静的成立条件)に従う
- compiler は index が範囲内だと証明できる場合だけ runtime bounds check を省略できる
- struct は `type Name struct { field: T }` と宣言し、`value.field` で field へアクセスする
- 配列と struct の代入および引数渡しは値コピーとする

array と struct は次の composite literal を持つ。

```ond
point := Point{x: 10, y: 20}
values := [4]u32{10, 20, 30, 40}
lookup := [8]u32{2: 100, 5: 200}
inferred := [...]u32{10, 20, 30}
```

- struct literal は `T{field: value}` の field 名付き形式とし、keyは`T`の直接field名とする
- array literal は key のない要素と、compile-time integer index を key とする `index: value` を許可する
  - 最初の key なし要素の index は 0、以降は直前の要素の index に 1 を加えた値とする
- `[...]T` の長さは最大 index に 1 を加えた値とし、その長さが `2^32-1` を超える場合は compile error とする
  - 要素がない `[...]T{}` は compile error とする
- field、index の重複と、固定長配列の範囲外 index は compile error とする
- 指定されなかった field と要素は zero value とする
- 初期化式は source 上の左から右へ 1 回ずつ評価する
- nested composite literalもそれぞれ型を明示する
- composite literalは指定型の値を生成し、`&T{...}`の参照先は[メモリ管理](./execution.md#メモリ管理)に従い生成する

### Structの埋め込み
<!-- ond-spec-id: type-system/struct-embedding -->

structのfield列に型名 `A` またはpackage修飾型名 `pkg.A` を置くと、その型の値を保持する埋め込みfieldを宣言する。\
型名が参照する型は、underlying typeがstructであるdefined typeに限る。\
field名は型名の最後のidentifier `A` とし、直接field名の一意性、fieldの可視性、layout、初期化および値copyには通常のfield規則を適用する。\
`B` の埋め込みfieldが型 `A` であるとき、`A` の値は `b.A` のようにfieldを選択して取り出す。

### Member選択
<!-- ond-spec-id: type-system/member-selection -->

structのselector `x.M` はfieldまたはmethodへの経路を選択する。\
深さ0をreceiver型の直接fieldと直接methodとし、埋め込みfieldを1段辿るごとに深さを1増やす。\
method候補には[通常のmethod呼出し](#method)が要求するreceiver条件を適用する。\
直接呼出しのcalleeとして使わないselectorでは、値baseのaddressabilityによって加わるpointer receiver methodを除いてmember選択を行い、fieldが一意に選ばれる場合はそのfieldを採用する。それ以外の場合は通常のmethod呼出しと同じ候補集合でmember選択を行う。\
method値では選択した経路に[method値の成立条件](#method値)を適用する。

各経路では末端memberの可視性を判定する。\
可視な候補を持つ最小深度を採用し、その深度に経路が1本あれば選択する。\
候補がない場合や、同じ最小深度に複数の経路がある場合はcompile errorとなる。\
同じ宣言へ至る別々の埋め込み経路も個別の候補として数える。

選択後はbaseを一度評価し、選択した埋め込み経路を辿った対象にfieldアクセス、method呼出し、またはmethod値の生成を適用する。\
fieldのaddressabilityはそのstorageを明示的なfield選択で参照した場合と同じとする。\
`x.A.M` のようにselectorを複数書いた場合は、記述された各selectorで独立にmember選択と可視性を検査する。

### Method
<!-- ond-spec-id: type-system/methods -->

methodはnamed typeに結び付いた通常関数の糖衣構文である。

```ond
type Counter struct { value: i32 }
func (counter: Counter) Value() -> i32 { return counter.value }
func (counter: *Counter) Add(amount: i32) { counter.value += amount }
```

- receiverは `T` または `*T` で、`T`を宣言したpackage内でだけ宣言できる
  - `T`のunderlying typeには[interface](#interface)で定義する型以外の型を使用できる
- value receiverは値をcopyし、pointer receiverはpointer値を渡す
  - method呼出しではreceiverの完全一致、addressableな値receiverの1段のaddress取得、receiverの1段の参照外しを許す
  - 埋め込み経路から得るreceiverにも同じ調整を適用する
  - 通常のfieldアクセスと明示変換はそれぞれの規則で解決する
- `nil`のpointer receiverも呼び出せる
  - 呼出し自体はfaultせず、method内でそのpointerを参照外しした時点で[managed referenceの参照外し](./runtime-behavior.md#managed-reference)を適用する
- 同じbase named typeではvalue/pointer receiverを通してmethod名を一意とする
  - field名とmethod名は相異なる
  - method名のnamespaceはtop-level関数名のnamespaceから独立する
- method名の先頭がASCII大文字なら他packageから呼べる
  - 非公開named typeの値でも、公開APIから型推論で得られた値に対する公開method呼出しは許可する
- `receiver.Method(arguments...)` はreceiverを1回評価した後、argumentsを左から右へ1回ずつ評価する
### Method値
<!-- ond-spec-id: type-system/method-values -->

値を表す式をbaseに取るselectorがmethodを選択すると、通常のmethod呼出しのcalleeとして直接使う場合を除き、receiverを束縛した関数値を生成する。\
concrete methodでは[member選択](#member選択)を適用し、経路末端のreceiver式の型と宣言のreceiver型の一致を要求する。\
埋め込み経路のfieldを辿る場合は通常のfieldアクセスを適用する。receiver型が一致しない場合はcompile errorとなり、`(&v).M`や`(*p).M`のように必要なaddress取得または参照外しを式に明示する。\
`Type.Method`のように型名をbaseとしてmethodを参照するとcompile errorとなる。\
interfaceをbaseとするselectorは、その型のmethod集合から要件を選択する。

関数値の型は選択したconcrete methodのreceiverを除いたsignature、または選択したinterface要件のsignatureから得る。parameter型の列、戻り値型の列、可変長parameterの有無を保持する。\
selectorの評価時にreceiverを一度評価し、結果を通常の値copyで束縛する。concrete value receiverではその値、concrete pointer receiverではmanaged reference値、interface receiverではinterface値を保持する。\
結果は非nilの関数値となる。[関数値の呼出し](./runtime-behavior.md#関数呼出し)で準備済みのargumentsを、このreceiverとともに選択したmethodへ渡し、methodの結果を返す。\
concrete pointer receiverのnil値は通常のmethod呼出しと同様に渡す。interface receiverは[interfaceの呼出し規則](#interface)を適用する。

## Interface
<!-- ond-spec-id: type-system/interfaces -->

interface型は1個以上のmethod要件を持つ。\
各method要件には先頭がASCII大文字のmethod名を指定し、名前をkeyとする。\
この条件を満たさないmethod要件には、名前の位置を主位置とするcompile errorを返す。\
signatureはreceiverを含まないparameter型の列、戻り値型の列、可変長parameterの有無で構成し、同一性は[型同一性](#型同一性)に従う。\
呼出し側から選択できるmethod要件には[methodの可視性](#method)を適用する。

interfaceのmethod集合は、直接書いたmethod要件と、構成するinterfaceのmethod集合の和集合とする。\
構成memberの型名は、underlying typeがinterfaceであるdefined typeを参照する。\
同じkeyと同じsignatureのmethod要件は1つにまとめ、同じkeyでsignatureが異なる場合や、構成経路が循環する場合はcompile errorとする。\
構成経路は構成memberとして記述した型名だけを辿る。

interface値はnil、またはreceiverのstorageと各method要件を満たすmethod実装との組である。\
copyはこの組を保持し、同じstorageとmethod実装を使う。\
interface値をoperandに取る比較は、片方をinterface型の式、もう片方を`nil`とする`==`と`!=`であり、結果型は`bool`とする。\
`==`はinterface値がnilのときにtrue、`!=`はその反転を返す。

interface methodの呼出しでは指定したmethod要件のsignatureを引数と戻り値に適用する。\
直接のinterface method呼出しではreceiverと引数に[関数呼出しの評価順と受渡し](./runtime-behavior.md#関数呼出し)を適用する。[method値](#method値)の呼出しでは束縛したreceiverと準備済みの引数を使う。\
引数の準備を終えた時点で、先に評価したreceiverがnilならtrapで停止する。\
それ以外はreceiverのstorageから選択された実装を呼び出す。

### Concrete型のmethod集合
<!-- ond-spec-id: type-system/concrete-method-set -->

defined typeまたはstruct型 `T` の値のmethod集合ではvalue receiver、managed reference `*T` の集合ではvalue receiverとpointer receiverを候補とする。\
無名struct型では埋め込みfieldを経由するmethodが候補となる。\
埋め込みstructを辿る場合は、外側の型が値かmanaged referenceかに応じてこの候補条件を埋め込み先にも適用する。\
各keyについて[member選択](#member選択)を適用し、一意の最浅経路がmethodを指す場合にそのmethodを集合へ入れる。\
interfaceのmethod要件との照合には各packageから共通に見える公開memberを用いる。\
値をaddressableにできるかどうかは、この集合に影響しない。

### Interfaceへの変換
<!-- ond-spec-id: type-system/interface-conversions -->

`x as I` は、静的な変換元型のmethod集合に `I` の各keyと完全に同じsignatureのmethodがある場合に成立する。\
変換元には、[concrete型のmethod集合](#concrete型のmethod集合)を持つ型またはinterface型を用いる。\
assignment、argument、returnには[型同一性](#型)を適用する。

変換元の式を一度評価し、変換元の型によって結果を次のように定める。

| 静的な変換元型 | 結果 |
| --- | --- |
| concrete value型 `T` | 評価時点の値を通常の値copyで新しいmanaged storageに格納し、選択された各実装と組み合わせる |
| managed reference型 `*T` およびunderlying typeがmanaged referenceであるdefined type | nilならnilとし、それ以外は参照が指すstorageを静的な変換元型の集合から選択された各実装と組み合わせる |
| interface型 | nilならnilとし、それ以外はstorageと変換先の各keyに対応する元の実装を保持する |

methodを呼び出すときは、concrete型で選択した埋め込み経路をstorageから辿り、value receiverにはその時点の値のcopy、pointer receiverにはその対象storageへのmanaged referenceを渡す。\
storageの生存期間と確保失敗は[メモリ管理](./execution.md#メモリ管理)に従う。
