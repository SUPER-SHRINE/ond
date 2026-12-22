# Memory、初期化、entry
<!-- ond-spec-id: language/v1-execution -->

本章は言語levelのmemory契約、初期化、entryを定義する。\
target固有の挙動はtarget profileを参照する。

## メモリ管理
<!-- ond-spec-id: runtime/memory-management -->

package-level variableのstorageはstartup segmentに置く。\
local variableやcomposite literalのstorageは、そこを指すmanaged referenceから有効な参照として到達できる間、同じ値を読み書きできる状態を保つ。\
内側の要素やfieldへの参照にも同じ生存条件を適用する。

`&T{...}`は[composite literal](./syntax.md#式)を一度評価し、その結果を保持する型`T`の新しいstorageを確保する。\
初期化が完了したstorageを指す`*T`を返す。\
size 0の型でも確保に成功するとnon-nilの参照を返す。\
確保に失敗した場合はtrapで停止する。

`make`およびpopulated slice literalはslice backing storageを確保し、sliceが到達可能な間その要素を保持する。`append`がcapacityを超える場合も新しいbacking storageを確保し、その要素を参照するmanaged referenceが残る間はold storageを保持する。

文字列値の有効なviewが到達可能な間は、共有するbacking storageを保持する。関数値が到達可能な間はcapture環境とその中のmanaged値を保持する。defer登録の保持値は当該callの完了まで、確定したreturn値は呼出元へ返すまで、それぞれ到達可能な値として扱う。

[buffer](./types.md#buffer)のハンドルは、到達可能な間、共有状態を保持する。\
確保したバイト領域は[free](./builtins.md#buffer操作)が解放するまで保持し、ハンドルやraw pointerが到達可能かどうかにかかわらず回収しない。

raw pointerの有効領域と生存期間は[raw pointer access](./runtime-behavior.md#raw-pointer-access)に従う。

bounds checkの失敗は追加のstack frameやheap allocationに依存しない。\
具体的なfault命令とdebug metadataはtarget仕様に従う。

## 初期化とエントリ
<!-- ond-spec-id: runtime/initialization-and-entry -->

本節の宣言集合、import列と初期化順は[role選択](./roles.md#対象集合と選択)後のsourceへ適用する。\
除外した宣言を`main`の個数やglobal集合へ数えず、選択部分の元のsource順を保持する。

- compilerはglobal initializerを適用する内部関数を生成できる
  - sourceの`init`は次項の通常関数規則に従う
- `init`は通常の関数名として宣言し、明示callで起動する
- 実行projectの`main` packageはparameterと戻り値を持たない`func main()`をちょうど1個宣言する
- `main` の return は正常終了 code `0` とする

全globalをzero初期化した後、rootから到達する各packageを一度ずつ初期化する。\
各packageの初期化を始める前に、依存先の初期化をすべて完了する。\
この依存条件を満たすpackage間の順序は実装が選ぶ。\
package内のglobal initializerはファイル名の辞書順、各fileの宣言順に適用する。\
同じ宣言内では初期値を左から右へ一度ずつ評価し、各評価が完了した時点で対応する変数に値を格納するか、束縛が`_`なら値を破棄する。\
途中でtrapが発生した場合は先行する格納を保持して停止する。\
すべての初期化が完了した後に`main.main`へ制御を渡す。

Kagura targetのruntime entryと正常終了後の制御経路は[Ond for Kagura Machine Profile v1](../../targets/kagura-v1/machine.md)に従う。

### パッケージレベルの変数の初期値
<!-- ond-spec-id: runtime/package-variable-initializers -->

package-level `var`では、型注釈を付けて初期値を省略すると、その変数は型のzero valueを保つ。\
初期値を指定する宣言は、各束縛に対応する単一値の式を一つずつ持つ。\
式は対応する型注釈を型文脈として評価し、注釈がある場合は結果型と宣言型の同一性を要求する。\
注釈がなければ対応する式の型を変数の型とする。

初期値を構成する式は次の形とし、いずれにも該当しない式を初期値に置くとcompile errorとなる。

| 式 | 成立条件と結果 |
| --- | --- |
| 定数式 | [定数式と定数値の規則](./declarations.md#宣言)に従う |
| 配列、struct、sliceの型付きliteral | 各要素またはfieldの初期値に本表を再帰的に適用し、[配列とstruct](./types.md#配列とstruct)および[slice](./types.md#slice)の規則で値を作る |
| mapの型付きliteral | 各要素のkey式とvalue式に本表を再帰的に適用し、[mapリテラル](./types.md#mapリテラル)の規則で値を作る |
| 配列またはstruct literalのアドレス `&T{...}` | literalを本表に従って評価し、[メモリ管理](#メモリ管理)に従って新しいstorageをheapに確保する |
| sliceまたはmapの`make` | [sliceの`make`](./builtins.md#51-make)または[map操作](./builtins.md#map操作)の規則で値を作る。指定したlength、capacity、hintは`u32`の定数式とする |
| `alloc(n)` | [Buffer操作](./builtins.md#buffer操作)の規則で値を作る。`n`は`u32`の定数式とする |
| package-level変数の格納先のアドレス `&place` | 下記の格納先の規則に従い、既存storageを指すmanaged referenceを得る |

格納先の根には、[名前と可視性の規則](./names-and-scopes.md#packageとimport)で参照可能なpackage-level `var`を置く。\
同じpackage内では宣言位置の前後を問わず格納先の型を解決する。\
型注釈がない場合も、初期値の構文が型を定めるときは、その式の部分値を評価する前に型を決定する。\
配列・struct・mapの型付きliteralでは指定した型、`[...]T`では[配列literalのindex規則](./types.md#配列とstruct)で長さを確定した型を使い、literalのアドレスはその型へのmanaged referenceとする。\
この型決定に必要な依存が循環する場合はcompile errorとなる。\
格納先から選べるのは、struct値の可視な直接fieldと、固定長配列値の範囲内にある定数整数indexの要素であり、この選択は繰り返せる。\
アドレスの取得は格納先の型と位置を用いて行い、変数や部分要素の格納値は評価しない。\
取得した参照は、以後も同じ格納先の値を指す。

Kagura targetの変数storageは[Objectの配置規則](../../artifacts.md#object)に従う。\
初期値を作るためのslice backing storage、map、bufferの確保は[heap allocator](../../targets/kagura-v1/machine.md#31-heap-allocator)を用い、初期値の評価中および格納後の参照の生存には[GCの規則](../../targets/kagura-v1/gc.md#回収とsafepoint)を適用する。\
確保に失敗するとtrapで停止する。

## Build Output
<!-- ond-spec-id: build/output -->

- compilerはsourceから[Object](../../artifacts.md)を生成し、linkerは[linking契約](../../linking.md)に従い[実行可能バイナリ](../../artifacts.md#実行可能バイナリ)を生成する
  - 配布ツールは実行可能バイナリを配布形式またはROMへまとめる
- assembly は中間生成物または診断用出力として生成できる
- 全packageとruntimeは静的にlinkし、呼出側が指定する配置値でaddressを解決する
- build toolはasset discoveryとresource IDを管理し、実行環境はdevice protocolとmemory mappingを定める
- 配布ツールは実行可能バイナリとassetを配布形式へ同梱する
- 正常終了後の制御経路はcallerが指定するtermination instructionsに従う
