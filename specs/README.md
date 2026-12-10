# Ond Specifications

[Ond規範の適用範囲](./ond/README.md)

この索引は、入力から成果物・実行環境までの契約を読む順に案内します。\
見出しは文書の整理単位であり、compilerの物理的な処理順を規定しません。\
各規則はリンク先を定義元とし、この索引では再定義しません。

## 1. 入力選択・字句・構文

Build設定によるpackageとsourceの選択、source形式、字句・構文の契約を参照します。

- [Packageとコンパイル単位](./ond/build/packages.md)（manifest、source探索、compile単位）
- [Project role設定と選択](./ond/build/roles.md)、[Role構文と可視性](./ond/language/v1/roles.md)
- [Ond Language v1](./ond/language/v1/README.md)
- [字句とsource形式](./ond/language/v1/lexical.md)
- [宣言と関数](./ond/language/v1/declarations.md)（構文）
- [式、演算、定数評価](./ond/language/v1/expressions.md)（構文）
- [文と制御構文](./ond/language/v1/statements.md)（構文）

## 2. 名前解決・型・静的条件

選択されたsourceと設定に対する名前解決、型・宣言の検査、静的条件の判定と診断を参照します。

- [Package、import、scope](./ond/language/v1/names-and-scopes.md)
- [型と値構造](./ond/language/v1/types.md)
- [宣言と関数](./ond/language/v1/declarations.md)（静的成立条件と診断）
- [式、演算、定数評価](./ond/language/v1/expressions.md)（静的成立条件と定数評価）
- [文と制御構文](./ond/language/v1/statements.md)（静的成立条件）
- [組み込み機能](./ond/language/v1/builtins.md)
- [Role構文と可視性](./ond/language/v1/roles.md)

## 3. 言語の実行時動作

言語契約は、値の評価順、制御の移動、メモリ操作、初期化とentryの外部観測結果を定めます。\
実行環境に関する入力、結果、副作用、停止やfaultの詳細は各定義元を参照します。

- [式、演算、定数評価](./ond/language/v1/expressions.md)（評価順と演算）
- [文と制御構文](./ond/language/v1/statements.md)
- [型と値構造](./ond/language/v1/types.md)（値構造とメモリ）
- [組み込み機能](./ond/language/v1/builtins.md)
- [Memory、初期化、entry](./ond/language/v1/execution.md)
- [Inline assembly](./ond/language/v1/inline-assembly.md)

## 4. Target、ABI、成果物

Target仕様は対象machine、ABI、target上のinline assemblyの外部契約を定めます。\
Objectとdebug metadataの形式は、それぞれの定義元を参照します。

- [Kagura v1 target](./ond/targets/kagura-v1/README.md)
- [Ond for Kagura Target Runtime Contract](./ond/targets/kagura-v1/machine.md)
- [Ond ABI for Kagura v1](./ond/targets/kagura-v1/abi.md)
- [Kagura v1 inline assembly](./ond/targets/kagura-v1/inline-assembly.md)
- [Objectと実行可能バイナリ成果物](./ond/artifacts.md)
- [実行可能バイナリ](./ond/artifacts.md#実行可能バイナリ)
- [Debug metadata v1](./ond/debug-metadata/v1.md)

HIRとMIRはコンパイラ内部表現として実装側で管理します。

## 5. Link、load、startup

Link契約はObject群とlink入力に対するsymbol解決、配置、relocationを定めます。\
load後の配置と起動状態は成果物およびtargetの定義元を参照します。

- [Objectと実行可能バイナリ成果物](./ond/artifacts.md)
- [Object linking](./ond/linking.md)
- [Kagura v1 machineとstartup](./ond/targets/kagura-v1/machine.md#4-startup)
- [実行可能バイナリ](./ond/artifacts.md#実行可能バイナリ)

## 6. Build、tools、適合確認

Buildとtoolsの契約は、操作、設定、cache、診断を定めます。\
適合要件は規範定義元とcaseを結び、caseは適合確認の入力と期待結果を定めます。

- [Build and package contracts](./ond/build/packages.md)、[ツールの責務とSDK用語](./ond/build/packages.md#責務)
- [Compile and link commands](./ond/build/commands.md)
- [Build cache](./ond/build/cache.md)
- [ond-unit 規範仕様](./ond/tools/unit.md)
- [Language Server command仕様](./ond/tools/language-server.md)
- [Conformance requirements](./ond/conformance/requirements.md)
- [Conformance case index](./ond/conformance/cases/README.md)
- [検証IDと規範定義元](./ond/conformance/implementation-index.md)
