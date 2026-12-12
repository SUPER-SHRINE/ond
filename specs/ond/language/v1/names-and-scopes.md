# Package、import、scope
<!-- ond-spec-id: language/v1-names-and-scopes -->

本章はpackage構成、import path、識別子解決、scope、shadowingを定義する。

## 構文
<!-- ond-spec-id: language/v1-names-and-scopes-grammar -->

次のEBNFは本章の構文を定義する。\
他章のproductionは[文法索引](./lexical.md#文法の定義元)を参照する。

```ebnf
SourceFile    = PackageClause ";" { SourceItem ";" } .
SourceItem    = ImportDecl | TopLevelDecl | RoleDecl .
PackageClause = "package" identifier .
ImportDecl    = "import" ( ImportSpec | "(" ImportSpec ";" { ImportSpec ";" } ")" ) .
ImportSpec    = [ identifier ] string_lit .
QualifiedIdent= identifier "." identifier .
```

SourceItemのimport順序とRoleDeclによる展開は[roleの検査規則](./roles.md#検査範囲とimport)に従う。

## Sourceとproject
<!-- ond-spec-id: language/source-and-packages -->

source fileとpackageは次節の構文・名前規則に従う。\
project manifestとsource探索は[package build](../../build/packages.md)を定義元とする。

## Packageとimport
<!-- ond-spec-id: syntax/packages-and-imports -->

各 file は先頭に 1 個の package clause を持つ。

- project root、manifestの名前、source探索は[Manifestとsource探索](../../build/packages.md#manifestとsource探索)に従う
- rootで`package main`を宣言したprojectは実行projectとする。実行projectのrootは`main` packageであり、`main.ond`と`func main`を含む
root直下の全`.ond` fileは`package main`を宣言する。\
実行projectのroot packageの論理package pathは、そのprojectの`[project].name`を`p`とすると`p`である。\
この`p`をrootのpackage成果物・公開interface・debug metadata・正規化した宣言identityの所属に用いる。\
通常の関数とglobalのlink symbolのnamespaceは[Link symbol規則](../../artifacts.md#link-symbolの名前と所属)に従う。\
library projectはrootの`main.ond`と`func main`がなくても編集・依存として利用できる。\
library rootにsourceがある場合、そのpackage名はproject名と一致する。
- 1 directory を 1 package とし、directory 内の全 `.ond` file は同じ package 名を宣言しなければならない
- project root 以外の package 名は directory 名と一致しなければならない
- project内のsubpackageのimport pathは`project名/相対directory`を`/`区切りで表す
library root packageのimport pathはproject名そのものとする。\
import pathの先頭にproject名がない入力はcompile errorとなる\
実行projectのroot packageをimport対象とする入力はcompile errorとなる
- `import alias "path"`はidentifierのimport aliasを宣言する
  - 構文は本章のImportDeclに従う
- grouped importの各ImportSpecは、記述順に個別のImportDeclとして扱う
- import aliasには参照できるidentifierを指定する
- alias を省略した import は、その package の宣言名で参照する
- package間のimportが循環する入力はcompile errorとなる

package-qualified name は `packageName.ExportedName` とする。

- `packageName` は import した package 名でなければならない
- `ExportedName` は先頭が ASCII 大文字の top-level identifier でなければならない
- package-qualified name は package value ではなく、import 先 package の top-level declaration を指す構文である

## Scopeとshadowing
<!-- ond-spec-id: syntax/scope-and-shadowing -->

- package-level declaration は package scope に属し、同一 package 内の全 file から見える
  - role限定宣言、import aliasと同じprojectのpackage-qualified参照には[role可視性](./roles.md#名前解決とscope)を併せて適用する
- import 名の scope は宣言した file に限る
  - 同じ package の別 file でも、使用する package は各 file で import する
- 同一 import path は file ごとに異なる alias で宣言できる
- 異なる import path が同じ参照名になる場合は compile error とし、少なくとも一方へ明示 alias を指定して区別する
- import 名と package-level declaration が衝突した場合は compile error とする
- 関数 parameter、method receiver、[名前付き戻り値](./declarations.md#名前付き戻り値)、関数本体直下の local declaration は、その関数本体の block scope に属する
- 戻り値名には `_` 以外のidentifierを用い、同じ関数のparameter名、receiver名、他の戻り値名および関数内に宣言するlocal名と区別する
  - 衝突はcompile errorとなり、内側のblockでの宣言にも同じ条件を適用する
- `switch`の各節の本体は独立したblock scopeを持ち、検査式と`case`定数は`switch`が置かれたscopeで解決する
- 内側の block で宣言した名前は、名前付き戻り値に関する条件を満たすとき、外側の block、import 名、package-level declaration を shadow できる
- 同一 block 内の同名の `var`、`const`、parameterと、同一 package scope 内の同名の top-level declarationには[role対象集合を含む重複規則](./roles.md#名前解決とscope)を適用する
- method名はreceiverのbase named typeごとのnamespaceに属する
  - 同じbase typeではvalue/pointer receiverを通して[role対象集合を含む重複規則](./roles.md#名前解決とscope)を適用し、top-level関数名のnamespaceから独立する
- `_` は blank identifier とし、宣言または代入の値を破棄する位置で使える
  - 値として参照できず、binding を作らない
- `:=` は現在の block に未宣言の `_` 以外の名前を 1 個以上含まなければならない
  - 既存名の再利用は、その block 内で既に見えている変数に限る
- local `var` と `const` の scope は宣言完了直後から始まる
  - package-level declaration の scope は package 全体とする
- `if` の init で宣言した名前は condition、両 branch から見える
  - `for` の init で宣言した名前は condition、post、loop body から見える
- [組み込み型名](./types.md#型)をbinding名に使う入力はcompile errorとなる
  - `type`・`var`・`const`・`:=`・関数宣言・関数宣言のparameterおよび名前付き戻り値でbindingを導入する名前として使用するとcompile errorとする
  - package/localの両scopeへ同じ検査を適用する
- struct field名と関数型の説明用parameter名はmemberまたは説明として扱い、組み込み型名の綴りも成立する
  - 型参照・field selector等では組み込み型名の綴りを通常どおり読み取れる
- 組み込み名`len`, `cap`, `make`, `append`, `delete`, `trap`, `sizeof`, `alignof`, `thisFile`, `thisLine`をbinding名に使う入力はcompile errorとなる
  - struct field 名など binding を作らない位置では使用できる
  - `str` は通常の識別子である

## 宣言の使用
<!-- ond-spec-id: language/v1-declaration-usage -->

[roleの検査範囲](./roles.md#検査範囲とimport)に従って選択した宣言と文に、同じ選択構成の名前解決を適用する。\
使用の判定には、型式、定数式、関数値の参照、埋め込み経路を経て選択したmethodなど、名前解決と型検査で確定する参照を用いる。\
関数literalのsignatureと本体の参照もその記述位置に含め、実行時の分岐や定数評価の結果にかかわらず判定する。

local変数、local定数、および関数・method・operator・関数literalのparameterと名前付き戻り値は、それぞれのbindingを読む参照を1個以上必要とする。\
methodとoperatorのreceiverはこの条件から除き、`_`はbindingを作らない。\
変数を値として評価する参照と、そのstorageのアドレスを取得する参照を使用に数える。\
名前付き戻り値では、`return`に明示した対応bindingも読取り参照となる。\
単純代入の変数そのものを指す代入先は書込みであり、複合代入、更新文、`_ = x`の右辺の`x`は読取りとなる。\
fieldや添字の代入先を求めるためにbaseや添字を評価する参照にも、この読取りの規則を適用する。

package-levelの非公開変数、非公開定数、非公開関数、非公開methodは、次の起点から参照を辿って到達できるとき使用済みとなる。

- 公開変数、公開定数、公開型、公開関数および公開method
- これらの型、signatureまたはreceiverが公開する型をreceiverとするoperator

公開する型は、公開宣言および上記のoperatorからfield型、要素型、mapのkey型・value型、参照先、underlying型、parameter型および戻り値型を反復して辿った型の集合とする。\
新たに辿り着いた型をreceiverとするoperatorのsignatureもこの集合を求めるときに辿る。
- 実行projectのentry `main`
- package-level宣言で`_`に対応する型注記と初期値

各宣言から、そのsignature、型注記、定義する型、初期値、本体で解決された参照を辿る。\
複数の名前を宣言する`var`と`const`では、共有した型注記と各名前に対応する初期値を、その名前の宣言に属する参照とする。\
operatorの呼出しからは、選択されたoperator宣言へ辿る。\
変数へ辿る参照には、local変数と同じ読取りの条件を適用する。

各import項目には、その項目が導入したaliasへ[同じfileのscope](#scopeとshadowing)で解決するpackage-qualified参照を1個以上必要とする。\
この判定はpackage-level宣言の到達性と独立に行う。

使用の条件を満たさない宣言またはimport項目には、その宣言位置を主位置とするcompile errorを返す。\
LSPの補完候補は通常のscopeと可視性に従い、使用に関するerrorを返すbindingも候補となる。
