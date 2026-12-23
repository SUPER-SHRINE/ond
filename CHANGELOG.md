# 変更履歴

このファイルには、Ondの利用者に影響する主な変更を記録する。

## 0.8.0

### Added

- パッケージ変数の初期値に、`&` で取得したグローバル変数のアドレス、スライスリテラル、定数を引数に取る `make` や `alloc` を使えるように変更
- パッケージ変数と関数内の式で使えるマップリテラルを追加
- バイト領域を明示的に確保・解放できる `buffer` 型と組み込み関数 `alloc`、`free` を追加
- `q16`・`q32` と同じ幅の整数との間でビット列を保つ `as bits` 変換と、固定小数点数のシフト・ビット演算に対応

### Changed

- 配列・構造体の定数を参照するときの一時コピーを削減
- スライスの容量に余裕があると判定できる場合に、`u32` の要素を1つ追加する `append` を最適化
- 呼び出し先が確定するインターフェースのメソッド呼び出しと、非公開の `map[u32]u32` の反復中に同じキーで値を引き直す処理を最適化

### Fixed

- Language Server で入力途中の `if` 条件のメンバー補完と、多段のフィールド参照の色分け・定義ジャンプを修正
- スライスの両境界を明示する既存の構文に合わせて型仕様を訂正
- インラインアセンブリのレジスタにマップを直接指定できないことを仕様に反映し、診断を改善

## 0.7.1

### Changed

- Kagura向けのq16・q32固定小数点演算と型変換を最適化し、実行命令数を削減。

## 0.7.0

### Added

- 名前付き戻り値と、レシーバを束縛するメソッド値を追加。
- 組み込みマップと、配列・スライス・マップを反復する `for ... in` を追加。
- 比較可能な構造体と配列の等値比較、およびマップのキーとしての利用に対応。
- 算術演算子を右辺の型ごとに定義できるように変更。
- 位置情報を文字列で返す `here()` を追加。

### Changed

- エスケープ解析を強化し、一時領域の確保を関数終了時にまとめて解放。LSP のホバーに参照先の領域を表示。
- 言語ツアーを構文ごとの参照ページに整理。

### Removed

- `thisFile()`、`thisLine()`、`sizeof()`、`alignof()` を削除。
- カスタムの添え字アクセス、添え字代入、`len` の演算子定義を削除。


## 0.6.0

### Added

- `raw *T`と`unsafe`、managed reference、slice、string、struct embedding、interface合成、lambda、variadic parameter、`switch`を追加
- `ond fmt`とLanguage Serverの整形、escape配置のhover表示を追加

### Changed

- Kagura向けABIを`ond-kagura-v4`、artifact contractをrevision `14`、ONDX ABI識別子を`4`に更新。旧成果物と実行fileは再ビルドが必要
- Genericsを削除し、型変換と成果物の型情報を整理
- 未使用の宣言とimportをcompile errorに変更

### Fixed

- LSPの`if`条件補完を修正
- 型変換診断のLSP／compiler間の同等性を回帰テストに追加（動作変更なし）


## 0.5.0

### Added

- 64ビット整数型 `u64`・`i64`、倍精度浮動小数点型 `f64`、固定小数点型 `q16`・`q32` を追加

### Changed

- Kagura向けABIを `ond-kagura-v2`、ビルド成果物の契約をrevision `8`、ONDXのABI識別子を `2` に更新
  - 0.4.0のビルド成果物と実行バイナリは再ビルドが必要
- 末尾パディングを含む構造体のサイズ上限を `u32` で表現できる範囲に明確化
- Kagura向けコンパイルで、条件を満たす数値演算、配列の境界検査、ポインター走査、集約値のコピーや戻り値の転送に伴う命令・メモリアクセスを削減

### Fixed

- `ond.toml` の `[resolve].ignore` に従ってソース探索からディレクトリを除外し、特殊文字を含む名前もそのまま扱うよう修正
- Language Serverで入力途中のローカル変数・引数の補完、演算式で初期化した変数のホバー型表示、宣言表示の空白を修正
- 集約値の転送中に発生したfaultを、デバッグ情報で読み取り・書き込みに正しく分類するよう修正

## 0.4.0

### Added

- `ond init`で説明付きの`ond.toml`と`main.ond`を生成し、既存fileを保持
- project roleと依存roleを導入し、Language Serverのrole構文に応じた解析・補完に対応
- Kagura向けinline assemblyの`asm`と`asm noreturn`を追加
- Windows x64 installerを追加
- Zensicalによるユーザーガイドと仕様サイトを追加
- `ond-unit`を追加し、Kagura環境でRAM、MMIO、fault、実行上限を判定。releaseとWindows installerに同梱

### Changed

- `ond link`の実行fileをJSONからONDX binaryへ変更し、startup、ROM/RAM、stack設定に対応
- compile、link、package cacheの既定出力先を`.ond/target`以下へ変更
- テスト専用buildを廃止し、通常sourceを`ond-unit`などの実行toolが扱う方式へ移行

### Removed

- `ond compile --test`、`.ondtest` sidecarおよび`test.ond`／`*_test.ond`の専用扱いを削除
- `hello` exampleを削除

## 0.3.0

### Added

- `ond compile --test`によるtest buildと`.ondtest` sidecar出力に対応
- Language Serverで通常/test sourceの解析cacheとtest宣言の補完に対応

### Changed

- `project.name`を必須とし、project名を先頭に置くimport pathと`[dependencies]`による依存登録へ移行
- `len` operatorの結果を単一の`u32`へ統一
- 規範仕様を`specs/ond/`へ集約し、適合要件とcaseを再編

### Fixed

- generic具体化診断に使用位置を集約し、暗黙数値helperの呼び出し範囲を`Call`、範囲外のf32から整数への変換faultを`InvalidConversion`として分類
- 配列`len`の評価とconst適格性、狭い符号付き整数の負値による配列index検査を修正

### Removed

- 組込みinterface型、変換、dispatchを削除し、動的dispatchは通常のstructとfunction pointerで明示する方式へ移行
- `OND_PATH`環境変数と`--library-dir`による依存指定を削除

## 0.2.0

### Added

- method receiverで1段階の暗黙的なアドレス取得と参照外しを追加

### Changed

- generic型の識別とsymbolを安定化
- operator宣言構文を変更し、所有packageに基づいて候補を選択して、旧形式`operator[T] [](values: *Vec[T], index: u32)`から新形式`operator (values: *Vec[T]) [](index: u32)`へ移行
- 配列長の上限`2^32 - 1`要素を明文化し、Kaguraでは`N * sizeof(T) > 2^32 - 1` byteとなるlayoutを拒否
- 単純代入のbounds checkを各write直前に行い、後続writeがtrapしても先に完了したwriteを保持
- specのsemantic ID検証を追加

### Fixed

- specialization cacheが具体化集合・型構造・生成定数・公開interfaceの変化を検出するよう修正
- nil interfaceへのmethod callでvtable不在を検査するよう修正
- pointer変数のmethod補完とpointer深度の型推論を修正
- LSPで依存packageのsourceを読み込み、未オープンファイルを含むプロジェクト診断を維持し、タブ終了後も診断を保持するとともにfile-level index更新とlibrary／executableのroot判定を修正

### Removed

- `load32`／`store32`を削除し、型付きpointerのindex読み書きへ移行
- machine／device管理の将来設計文書をGakudenへ移管し、Ondの配布archiveから除外

## 0.1.3

### Added

- Windows／Linux配布物に、同梱binaryの第三者ライセンス情報を追加。
- Release配布時にcredential／秘密鍵ファイルをGit管理対象から除外。

### Changed

- Windows／Linux配布archiveとLanguage Server、全workspace packageのversionを0.1.3へ更新。

---
## リポジトリ移行前のバージョン履歴
以下はこのリポジトリにアップロードする以前の内容のため release, tag としては存在していない

## 0.1.2

### Added

- マシン機能の非規範設計案とロードマップ6文書を、Windows／Linux配布物の`docs/design/`へ収録。
- Windows／Linux配布archiveとLSPのSHA-256、size、Git commitを記録するcanonical manifest v1。
- descriptorと配布物を照合するmanifest生成・検証scriptとfixture回帰検査。

### Changed

- 同じReleaseの再実行では同一hashのassetを再利用し、異なるassetの上書きを停止する。
- native smoke testでLSPが返すversionをworkspace versionと照合する。

## 0.1.1

### Added

- Linux x86_64（glibc）向けの`ond`、`ond-lsp`とtar.gz／SHA-256配布経路。
- Windows／Ubuntu 22.04の品質検査・release smoke testと対象別配布物の集約。
- ローカルでも利用できる配布archive生成script。

### Changed

- developに含まれるOndロゴ更新を収録。
- Git tagとworkspace version、mainへの到達性を検証してからreleaseを作成。


## 0.1.0

最初の開発者向けリリース。

### Added

- Ond v1の構文、意味論、組み込み機能に関する規範仕様と利用者向けマニュアル。
- target非依存のfrontend、型検査、HIR、MIR、validator。
- Kagura v1向けMIR backend、Object形式、linker、LinkedImage形式。
- 複数package、path依存、Git依存、lockfile、差分build cacheに対応した`ond` CLI。
- 補完、hover、定義参照、参照検索、rename、semantic tokens、診断を提供する`ond-lsp`。
- compiler-coreとKagura backendの適合テスト、およびCLIとLanguage Serverの回帰テスト。
- generic型のpointer receiver methodと、型argumentを持つ名前付きinterface。generic interfaceを所有するpackageでは、公開methodへ委譲するgeneric operatorも宣言できる。
- `trap "reason"`と、fault分類・source mapping・stack trace用unwind情報を持つ`.onddebug` sidecar。

### Changed

- 0.1.0の公開準備として、対応環境、配布方法、既知の制約、再現性の基準を明文化した。
- compilerは同じ関数本体の独立した複数エラーを収集し、型不一致に期待型・実際型と明示interface変換の案内を表示する。generic本体の未定義名は未使用でも定義位置で検出し、具体化依存のエラーは定義を主位置、使用箇所を関連位置として報告する。
- Language Serverの補完、hover、rename、semantic tokensをgeneric method・operator・関数の返り値・不完入力へ広げた。

### Known limitations

- 言語、ABI、MIR、Object／LinkedImage、Rust公開APIの後方互換性は保証しない。
- 正式な検証環境はWindows x64とRust 1.91.1に限定する。
- ROM生成、asset配置、実行環境の構成は、対象実行環境向けのtoolやlibraryが提供する。
- 差分buildのcache garbage collectionは未実装である。

0.1.3は本リポジトリで最初のリリースです。\
0.1.0〜0.1.2の変更記録は移行前の履歴で、対応するtagとReleaseは本リポジトリへ移行していません。
