# here

`here()`は、`here()`を書いた位置の論理パスと行番号を含む文字列を返す組み込み関数です。

## 呼び出し位置を得る

エラー報告やログに、呼び出し位置の情報を添えるときに使えます。

```ond title="main.ond"
package main

func main() {
    var location: string = here()
    _ = location
}
```

`game`プロジェクトの`main.ond`の4行目に書いた場合、`game/main.ond [4]`のような文字列になります。\
論理パスと行番号の並びや区切りは実装によって異なります。\
パッケージとソースの配置は[パッケージ宣言](../packages/declarations.md)を参照してください。\
位置と定数式に関する契約は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#6-here)を参照してください。
