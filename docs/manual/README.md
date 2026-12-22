# ユーザー向けドキュメント

インストール手順ではOnd 0.7.1の配布物を例にしています。

仕様の一般規則は[Specs](../../specs/README.md)を参照してください。

## はじめに

- [Ondの思想](getting-started/overview.md) — CPU・機器・プログラミング言語の役割と、Ondが目指すことを説明します
- [インストール](getting-started/installation.md) — 各種インストール方法を説明します
- [最初のプログラム](getting-started/first-program.md) — 小さなプログラムを作り、実行fileを生成します
- [ビルドと起動の手順](getting-started/build-and-launch.md) — 生成物と実行開始までの準備を説明します

## 言語ツアー

言語ツアーは Ond 0.7.1 を対象にしています。

- [main関数](language-tour/main-function.md)
- [コメント](language-tour/source/comments.md)
- [識別子](language-tour/source/identifiers.md)
- [文の区切り](language-tour/source/statement-separators.md)
- [変数](language-tour/declarations/variables.md)
- [定数](language-tour/declarations/constants.md)
- 型
  - 組み込み型
    - [整数](language-tour/types/builtins/integers.md)
    - [浮動小数点数](language-tour/types/builtins/floating-point.md)
    - [固定小数点数](language-tour/types/builtins/fixed-point.md)
    - [真偽値（bool）](language-tour/types/builtins/booleans.md)
    - [文字列（string）](language-tour/types/builtins/strings.md)
    - [バイトバッファ（buffer）](language-tour/types/builtins/buffer.md)
  - [定義型](language-tour/types/defined-types.md)
  - [型変換](language-tour/types/conversions.md)
  - [構造体](language-tour/types/structs.md)
  - [インターフェース](language-tour/types/interfaces.md)
  - [配列](language-tour/types/arrays.md)
  - [スライス](language-tour/types/slices.md)
  - [マップ](language-tour/types/maps.md)
  - [ポインタ](language-tour/types/pointers.md)
  - [nil](language-tour/types/nil.md)
- 関数
  - [関数の宣言](language-tour/functions/declarations.md)
  - [関数の呼び出し](language-tour/functions/calls.md)
  - [戻り値](language-tour/functions/returns.md)
  - [可変長引数](language-tour/functions/variadic-arguments.md)
  - [メソッド](language-tour/functions/methods.md)
  - [関数型と関数値](language-tour/functions/function-types.md)
  - [関数リテラル](language-tour/functions/function-literals.md)
- 演算子
  - [算術演算子](language-tour/operators/arithmetic.md)
  - [比較演算子](language-tour/operators/comparison.md)
  - [論理演算子](language-tour/operators/logical-operators.md)
  - [bit演算子](language-tour/operators/bitwise-operators.md)
  - [演算子の定義](language-tour/operators/definitions.md)
- 代入
  - [代入](language-tour/assignment/simple.md)
  - [複合代入](language-tour/assignment/compound.md)
  - [インクリメントとデクリメント](language-tour/assignment/increment-and-decrement.md)
- 制御フロー
  - [if](language-tour/control-flow/if.md)
  - [switch](language-tour/control-flow/switch.md)
  - [for](language-tour/control-flow/for.md)
  - [break](language-tour/control-flow/break.md)
  - [continue](language-tour/control-flow/continue.md)
  - [defer](language-tour/control-flow/defer.md)
- 組み込み関数と構文
  - [len](language-tour/builtins/len.md)
  - [cap](language-tour/builtins/cap.md)
  - [make](language-tour/builtins/make.md)
  - [append](language-tour/builtins/append.md)
  - [delete](language-tour/builtins/delete.md)
  - [here](language-tour/builtins/here.md)
  - [trap](language-tour/builtins/trap.md)
- パッケージ
  - [パッケージ宣言](language-tour/packages/declarations.md)
  - [インポート](language-tour/packages/imports.md)
  - [スコープ](language-tour/packages/scopes.md)
  - [公開範囲](language-tour/packages/visibility.md)
  - [role](language-tour/packages/roles.md)
- メモリ
  - [参照](language-tour/memory/address.md)
  - [参照外し](language-tour/memory/dereference.md)
- unsafeと低水準操作
  - [rawポインタ](language-tour/unsafe/raw-pointers.md)
  - [インラインアセンブリ](language-tour/unsafe/inline-assembly.md)

## リファレンス

- [`ond.toml`リファレンス](reference/manifest.md)

## ツール

- [ond-unit の使い方](tools/unit.md)
- [Language Serverの利用](tools/language-server.md)
