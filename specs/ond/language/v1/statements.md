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
- `for`は[構文一覧](./syntax.md#文)で定める無条件、条件付き、3 clauseの形を持つ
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
- `return` は現在の関数を終了する
- `trap`の停止とdebug理由の記録は[builtin trap](./builtins.md#8-trap)に従う

### `defer`
<!-- ond-spec-id: statements/defer -->

`defer` は、文へ到達した関数 invocation の終了処理を block で登録する。

```ond
func process() -> i32 {
    var first = alloc[u8](32)
    defer {
        free(first)
    }

    if needExtra() {
        var extra = alloc[u8](64)
        defer {
            free(extra)
        }
    }

    return 0
}
```

- 登録済みの defer block は、関数本体末尾への到達または `return` による正常終了時に、登録と逆の順序で各 1 回実行する
- `asm noreturn`による外部移行は正常終了ではなく、登録済みdefer blockを実行しない
- `return` の戻り値とその副作用は defer block より先に評価する
  - 確定済みの戻り値はdefer完了後も保持する
- defer block 内の式は登録時ではなく実行時に評価し、参照する local variable のその時点の値を使う
  - local storage は defer block の実行完了まで有効とする
- deferの登録集合は、そのinvocationで到達したdefer文によって定まる
- defer block は宣言、代入、call、`if`、およびネストした `for` を含む通常の block とする
  - block内の`return`と別の`defer`はcompile errorとなる
- defer block 内の `break` と `continue` は、その block 内にネストした最内の `for` だけを対象にできる
- deferの位置は`for` body外を成立条件とし、各deferサイトへの登録は関数invocationにつき最大1回となる
- defer block が正常に完了する限り、残りの登録済みdefer blockを引き続き実行する
  - faultはその場で実行を終了し、非終了のblockではその処理を継続する
- defer block内で呼んだ関数の戻り値はblock内で処理または破棄できる
  - 失敗を呼出元へ返す終了処理は通常処理として明示的に実行する
