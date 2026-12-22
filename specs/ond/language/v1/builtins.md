# Built-ins v1
<!-- ond-spec-id: builtins/v1 -->

本章は組み込み関数と専用構文を定義する。

## 1. 一覧
<!-- ond-spec-id: builtins/index -->

### 組み込み関数
<!-- ond-spec-id: builtins/functions -->

| Name | Signature                                                         | Summary |
| --- |-------------------------------------------------------------------| --- |
| `here` | `here() -> string` | 呼出しを書いたsource位置を返す |

### 組み込み構文
<!-- ond-spec-id: builtins/syntax -->

| Name | Form | Summary |
| --- | --- | --- |
| 長さ `len` | `len(value)`（配列、slice、`string`、map、`buffer`） | 要素・byte・entryの数を`u32`で返す |
| 容量 `cap` | `cap(value)`（`value: []T`） | slice capacityを`u32`で返す |
| slice生成 `make` | `make(T, length[, capacity])` | zero初期化したsliceを生成する |
| map生成 `make` | `make(M[, hint])` | 空のmapを生成する |
| バッファ確保 `alloc` | `alloc(n)` | [バイト領域を確保する](#buffer操作) |
| バッファ解放 `free` | `free(b)` | [バイト領域を解放する](#buffer操作) |
| map削除 `delete` | `delete(m, k)` | 一致するentryを削除する |
| slice追加 `append` | `append(slice, value, ...)`または`append(slice, other...)` | slice末尾へ要素を追加する |
| `trap` | `trap "reason"` | 理由をdebug metadataへ記録し、回復不能なCPU trapで停止する |

## 4. `len`
<!-- ond-spec-id: builtins/len -->

### 4.1 配列に対する `len`
<!-- ond-spec-id: builtins/len-arrays -->

```ond
var size: u32 = len(bytes)
```

配列と、underlying型が配列である名前付き型に、以下の規則を適用する。

- 配列長`N`を表すcompile-time constant `u32`を返す
- operand は通常どおり一度評価する

配列lenはoperandの型情報から解決するbuiltin構文である。\
operandに通常callを含む`len(f())`は、const初期値など定数値を要求する位置ではcompile errorとなる。

operand 内で評価される定数変換は範囲検査の対象となり、表現範囲外なら compile error とする。\
`&&` / `||` の短絡評価で未評価となる部分には、通常の短絡規則を適用する。

### 4.2 Sliceに対する`len`と`cap`
<!-- ond-spec-id: builtins/len-cap-slices -->

`len(s)`と`cap(s)`はslice `s`を1回評価し、それぞれviewのlengthとcapacityをruntime `u32`値で返す。\
結果は実行時値であり、const式には使えない。

### 4.3 文字列に対する`len`
<!-- ond-spec-id: builtins/len-string -->

`len(s)`は`s: string`を一度評価し、そのbyte数を`u32`値で返す。`s`が定数式の場合、この`len(s)`も定数式となる。例えば`len("日本語")`は`9`を返す。

`buffer`に対する`len`は[Buffer操作](#buffer操作)に従う。

## 5. Slice組み込み
<!-- ond-spec-id: builtins/slices -->

### 5.1 `make`
<!-- ond-spec-id: builtins/make-slice -->

`make`の第1引数はslice型`[]T`を指定し、第2・第3引数はlengthとcapacityを表す式である。
`make(T, length)`と`make(T, length, capacity)`は、backing storageのcapacity個すべての要素cellを型`T`のzero valueに初期化したsliceを返す。\
capacityが0なら結果はzero slice値であり、capacityが正で`T`のsizeが0でもbacking storageはnonzero base addressを持つ。\
`length`と明示capacityの型は`u32`とし、省略時のcapacityはlengthとする。\
`length <= capacity`を要求する。

### 5.2 `append`
<!-- ond-spec-id: builtins/append-slice -->

`append(s, v0, v1, ...)`は1個以上の個別要素、または単一のslice展開`append(s, other...)`を受け取り、追加後のsliceを返す。\
一回の呼出しでは個別要素列かslice展開のどちらか一方を使う。\
`append`の展開元は一つのslice式とする。

- 追加要素をsource順に一度評価する
- 追加数とlengthの和がcapacity以下なら、既存backing storageを使って追加要素を書き込み、結果sliceのlenをその和とする
- capacityを超える場合は追加後の全要素を保持する新しいbacking storageを確保し、結果sliceのlenを追加後の要素数とする
- 新しいcapacityは追加後のlength以上であり、その拡大量は実装裁量とする
- 追加sourceがdestinationのbacking storageと重なる場合も、追加前に観測したsource要素列を追加結果へ順序どおりcopyする
- allocation失敗はtrapで停止する

## 6. `here`
<!-- ond-spec-id: builtins/here -->

```ond
report(here())
```

`here()`は引数を0個取り、評価時に呼出し位置の論理source pathと行番号を含む不変のUTF-8 `string`を返す。\
論理source pathは、呼出しを含むfileの[論理package path](./names-and-scopes.md#packageとimport)とfile名を`/`で連結したものとする。project自身と依存projectに同じ規則を適用し、物理pathは結果に含めない。\
compilerへの入力で論理package pathが空のrootを表す場合は、file名を論理source pathとする。

行番号は`here`のidentifier tokenが始まる[物理source行](./lexical.md#source形式)を1から数えた値とする。関数内の`here()`は、その関数本体内の位置を返す。\
結果中の行番号は、他の数字と接しない10進のASCII数字列で表す。論理source pathと行番号の配置や区切りは実装裁量とする。

引数のある呼出し、`u32`の範囲を超える行番号、[定数式](./declarations.md#宣言)を要する文脈での使用はcompile errorとなる。\
結果に必要なstorageの確保に失敗した場合は、[heapの規則](./execution.md#メモリ管理)に従いtrapで停止する。

## 8. `trap`
<!-- ond-spec-id: builtins/trap -->

```ond
trap "player index is out of range"
trap `raw reason`
```

- `trap`はCPU trapで実行を終了するstatementである
- operandはquoted/raw string literalを1個取り、それ以外の入力はcompile errorとなる
- literalはUTF-8として有効でなければならない
  - escapeは通常の文字列literalと同じ規則でdecodeする
- 理由はObject内のdebug metadataへ格納する
- linkerは理由を`.onddebug`へ移し、実行命令は引数なしのCPU trapとする

## 9. 名前解決上の注意
<!-- ond-spec-id: builtins/name-resolution -->

binding名は[scopeの組み込み名規則](./names-and-scopes.md#scopeとshadowing)に従い検査する。\
field名等のmember名には組み込み名の綴りを使える。

## 10. 入力の成立条件
<!-- ond-spec-id: builtins/compile-errors -->

引数の個数・型・結果は各組み込みの[len](#4-len)、[here](#6-here)の定義を適用する。\
`trap`のoperandは[trap](#8-trap)の定義に従う。各組み込みの成立条件を満たさない入力はcompile errorとなる。

## Map操作
<!-- ond-spec-id: builtins/maps -->

以下では`M`をunderlying型が`map[K]V`の型、`m`を型`M`の式とする。key式`k`は`K`を型文脈とし、確定型が`K`と同一であることを要求する。\
entryの一致は[Keyの型と照合](./types.md#keyの型と照合)に従う。各操作の式は[式の評価順](./runtime-behavior.md#式の評価)に従い一度ずつ評価する。\
`m[k]`の読取り・書込みと`len(m)`には以下の組み込み操作を適用する。

| 形式 | 動作 |
| --- | --- |
| `make(M)`、`make(M, hint)` | 独立した空の非nil mapを生成し、型`M`の値を返す。`hint`は`u32`の式とし、実装は初期格納領域の決定に使える |
| `m[k]` | 一致したentryのvalueを型`V`の値としてcopyする。一致しない場合、または`m`がnilの場合は`V`のzero valueを返す |
| `m[k] = v` | 一致したentryのvalueを評価済みの`v`のcopyに置き換える。一致しない場合は評価済みのkeyとvalueをcopyしてentryを1個追加する |
| `delete(m, k)` | 一致したentryを削除する。nil mapまたは一致するentryがない場合はmapを変更しない。単独の文として使用する |
| `len(m)` | 現在のentry数を実行時の`u32`値で返す。nil mapなら`0`を返す |

`m[k] = v`は左辺と右辺がそれぞれ1個の単純代入として成立し、`v`の確定型は型文脈`V`と同一とする。\
[代入評価](./runtime-behavior.md#代入評価)に従い`m`、`k`、`v`を評価する。書込み時に`m`がnilなら、entryの変更を行わずtrapで停止する。\
`make`またはentry追加で必要なstorageの確保に失敗した場合、または追加後のentry数が`u32`の範囲を超える場合にはtrapで停止する。\
`m[k]`の読取り結果は値であり、map内のstorageを参照するaddressableな式として扱わない。\
ローカルの`var`、`:=`、`=`で左辺が2個、右辺全体がmap index式1個のときは、第1結果を上表の読取り値、第2結果を一致するentryの有無を表す`bool`値とする。型と値の順序は通常の宣言・代入規則を適用する。

## Buffer操作
<!-- ond-spec-id: builtins/buffer -->

`alloc(n)`は`n`を`u32`の型文脈で一度評価し、確定型が`u32`のときに成立する。\
`n = 0`では`buffer`のzero valueを返す。\
`n > 0`では4バイト境界に整列した連続する`n`バイトの領域を作り、全バイトを`0`で初期化し、使用中の`buffer`値を返す。\
領域の先頭アドレスは、確保から解放まで一定とする。\
対象profileで必要な確保サイズを表現できない場合、または領域もしくはハンドルの確保が失敗した場合はtrapで停止する。

`free(b)`は`b`を`buffer`の型文脈で一度評価し、確定型が`buffer`のときに成立する。\
戻り値のない単独の文または[遅延呼出し](./statements.md#defer)として使用する。\
zero valueでは状態を変えずに完了する。\
使用中の値では、領域をその場で再利用可能にし、同じ確保を参照するすべての値を解放済みとする。\
解放済みであればtrapで停止し、別の確保が同じアドレスを使用していてもその状態を変更しない。

`len(b)`および`b[i]`では、`b`のunderlying型を`buffer`とする。\
`len(b)`は`b`を一度評価して、使用中なら確保時の`n`、zero valueなら`0`を実行時の`u32`値で返す。\
解放済みの値に対する`len`はtrapで停止する。

`b[i]`では`b`、`i`をこの順に一度ずつ評価し、`i`を`u32`の型文脈で解決して確定型に`u32`を要求する。\
読み取りでは`u8`値を返し、書き込みでは`u8`値を格納する。\
各読み取りおよび各書き込みの直前に、値が解放済みでないことと、`i`が領域のバイト数未満であることを検査する。\
解放済み、または範囲外であれば、そのアクセスを行わずtrapで停止する。\
zero valueの範囲検査には長さ`0`を使う。\
要素は書き込み先として成立する。要素自体のmanaged referenceを取得する式は成立しない。\
[代入評価](./runtime-behavior.md#代入評価)の読み取りと書き込みの双方にこの検査を適用する。

`unsafe`内の`b as raw *u8`は、underlying型が`buffer`の式`b`を一度評価する。\
使用中の値から領域の先頭バイトのアドレスを得る。zero valueと解放済みの値からの変換はtrapで停止する。\
得たraw pointerの参照先と生存期間は[raw pointer access](./runtime-behavior.md#raw-pointer-access)の規則を適用し、利用側が管理する。

## 11. 関連仕様
<!-- ond-spec-id: builtins/related-specifications -->

- [Ond Language v1](./README.md)
- [Ond Debug Metadata v1](../../debug-metadata/v1.md)
- [適合と実装追跡](../../conformance/implementation-index.md)
- [Ond for Kagura Machine Profile v1](../../targets/kagura-v1/machine.md)
