# 文と制御構文
<!-- ond-spec-id: language/v1-statements -->

本章は文、制御フロー、deferを定義する。

## 構文
<!-- ond-spec-id: language/v1-statements-grammar-reference -->

文法の定義は[構文一覧](./syntax.md#文)を参照する。

## 静的成立条件
<!-- ond-spec-id: language/v1-statements-static-reference -->

静的成立条件の定義は[静的検査](./static-checking.md#文)を参照する。

## 文と制御構文
<!-- ond-spec-id: statements/control-flow -->

- 文はsemicolonで区切り、sourceの改行に[semicolon挿入規則](./lexical.md#semicolonと改行)を適用する
- block は `{}` で囲む
- `if`は式のconditionを取り、丸括弧は通常の式のグループ化として解釈する
- `if`、`else`、`for` は必ず block を伴う
- `if` と条件付き `for` の条件の型条件は[静的検査](./static-checking.md#文)に従う
- `for`は[構文一覧](./syntax.md#文)で定める無条件、条件付き、3 clause、反復の形を持つ
- `if`はinitがあれば1回実行してからconditionを1回評価し、trueならthen block、falseならelse節へ進み、else節の省略時は後続文へ進む
- 条件付き`for`は各反復の前にconditionを評価し、trueならbodyへ、falseならloop後続文へ進む
- 3 clause形式の`for`でconditionが省略された場合、conditionはtrueとして扱う
- 3 clause形式の`for`はinitがあれば1回実行してからconditionを評価し、trueならbodyへ、falseならloop後続文へ進む
- 無条件`for`は初回からbodyを実行する
- loop bodyからの遷移は次の表に従う

| bodyの終了経路 | 無条件形式 | 条件付き形式 | 3 clause形式 |
| --- | --- | --- | --- |
| 通常完了 | 次のbody | condition評価 | post、condition評価 |
| `continue` | 次のbody | condition評価 | post、condition評価 |
| `break` | loop後続文 | loop後続文 | loop後続文 |

- 3 clause形式でpostが省略された場合、body通常完了後と`continue`後はcondition評価へ進む
- `break` と `continue` は最内の `for` を対象とする
- `return` は[返却規則](#return)に従って現在の関数を終了する
- `trap`の停止とdebug理由の記録は[builtin trap](./builtins.md#8-trap)に従う

### `for ... in`
<!-- ond-spec-id: statements/collection-iteration -->
<a id="collection-iteration"></a>

対象式は入口で一度評価する。アドレスを取得できる配列式ではその格納先を確定し、その他の配列式では得られた配列値を保持する。slice は入口で得られた参照範囲を保持し、map は入口で得られた map を保持する。

配列と slice は添え字の昇順に反復する。map は保持した map の各エントリを一度ずつ反復する。空の対象および nil map では本体を実行せず後続文へ進む。各反復の開始時にその要素または key と value を読み、対応する束縛を値のコピーで初期化する。元の格納先への後続要素の書き込みは、その要素を読む時点の値に反映される。

本体の通常完了と `continue` は次の要素へ進む。`break` は後続文へ進む。map の反復規則は、走査中に対象 map へエントリを追加・削除しない場合に適用する。

### `switch`
<!-- ond-spec-id: statements/switch -->

`switch`は検査式と、`case`または`default`で始まる節をsource順に持つ。\
検査式は[比較可能型](./expressions.md#組み込み等値比較)、関数型、interface型、または後者2種をunderlying型とするdefined typeの単一値を生成する。\
各`case`には検査式の型を文脈とする1個以上の[定数式](./declarations.md#宣言)を記述し、各定数の確定型は検査式の型と同一とする。\
関数型とinterface型の`case`定数には、その型の`nil`値を用いる。\
畳み込み後に組み込みの`==`で等しい定数が複数ある場合、または`default`が複数ある場合はcompile errorとなる。

`switch`に到達したときは検査式を一度評価し、得た値が`case`のいずれかの定数と組み込みの`==`で等しければ、その定数を持つ節の本体を実行する。\
一致する定数がなく`default`があれば、`default`の位置にかかわらずその本体を実行する。\
一致する定数と`default`の両方がなければ、`switch`の後続文へ進む。

節の本体が通常完了すると、`switch`の後続文へ進む。\
`fallthrough`は直後に別の節がある本体の直下の末尾にだけ置くことができ、到達すると直後の節の本体を無条件で実行する。\
各節の本体には[節のscope](./names-and-scopes.md#scopeとshadowing)を適用し、`break`、`continue`、`return`および`defer`は通常の対象と動作に従う。

### `return`
<!-- ond-spec-id: statements/return -->

戻り値を持つ関数の正常終了は、戻り値を明示した `return` による。\
[名前付き戻り値](./declarations.md#名前付き戻り値)を持つsignatureでは、宣言した各位置に1式を記述し、名前付きの位置にはその位置のbindingを指す識別子を記述する。\
グループ化の括弧は識別子を囲める。位置の個数、bindingまたは結果型が合わないとcompile errorとなる。

`return` では、無名の各位置の式を左から右へ評価して、それぞれの値を確定する。\
次に[登録済みのcall](#defer)を実行し、すべてのcallが正常完了した時点で名前付きの各bindingの値を読む。\
確定済みの無名の値と読み取った名前付きの値をsignatureの順序で呼出元へ返す。\
無名の値の評価または登録済みのcallがfaultで停止した場合、呼出元への値の返却には進まない。

### `defer`
<!-- ond-spec-id: statements/defer -->

`defer call`は、現在の関数呼出しの正常終了時に行うcallを登録する。operandは関数値、トップレベル関数、methodまたは関数literalをcalleeとするcall式、もしくは[`free(b)`](./builtins.md#buffer操作)である。`defer { ... }`は構文エラーとなる。

- 文へ到達するたび、通常の[callの評価と引数の準備](./runtime-behavior.md#関数呼出し)を行い、calleeまたは調整後のreceiverと受渡しに使うargumentsを保持する。登録する外側のcallはこの段階では起動しない。operand評価が途中で停止した場合は、登録を完了しない。
- `defer free(b)`では登録時に評価した`b`の値を保持する。解放とその検査は登録したcallの実行時に行う。
- 同じ文への到達ごとに個別に登録する。loop bodyを反復する場合もこの規則を適用する。
- その関数本体の末尾への到達または[`return`](#return)による正常終了時に、各登録を逆順で一度ずつ実行する。
- 保存したcalleeまたはreceiverとargumentsで呼び出し、callの戻り値を破棄する。nil検査などcallの起動に伴う検査は実行時に行う。保持中の値と確定済みの戻り値には[メモリ生存規則](./execution.md#メモリ管理)を適用する。
- faultで停止する経路および`asm noreturn`による外部移行では、残りの登録を起動しない。
