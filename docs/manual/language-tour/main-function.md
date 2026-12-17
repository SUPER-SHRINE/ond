# main関数

`main`関数は、実行プロジェクトでプログラムの処理を始める入口です。\
[グローバル変数の初期化](declarations/variables.md#グローバル変数の初期化)が終わると、`main`が呼び出されます。

## mainを宣言する

ルートパッケージ`main`に、引数も戻り値もない`func main()`を一つ宣言します。

```ond title="main.ond"
package main

func main() {
    var ready: bool = true
    _ = ready
}
```

正常に終了すると終了コード`0`になります。\
ライブラリは`main`関数がなくても、実行プロジェクトから依存先として利用できます。

`main`の呼び出しと終了コードは[実行仕様](../../../specs/ond/language/v1/execution.md#初期化とエントリ)、ルートパッケージは[名前とスコープの仕様](../../../specs/ond/language/v1/names-and-scopes.md#packageとimport)を参照してください。
