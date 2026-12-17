# Ondの開発

このリポジトリでは、Kagura v1向け言語Ondのコンパイラー、リンカー、開発ツールをRustで開発しています。\
利用者向けの案内は[ユーザー向けドキュメント](docs/manual/README.md)を参照してください。

## 開発環境

Rustは[`rust-toolchain.toml`](rust-toolchain.toml)で指定した`1.91.1`を使い、`rustfmt`と`clippy`も導入してください。\
ソース管理にはGitを使います。\
全体品質検査と文書サイトの生成にはPowerShell 7が必要です。

## ビルドと動作確認

リポジトリのルートでワークスペース全体をビルドし、`ond`のヘルプを表示します。

```console
cargo build --workspace --locked
cargo run --locked -p ond-cli --bin ond -- --help
```

実行ファイルは`target/debug/`に`ond`、`ond-lsp`、`ond-unit`として生成されます。\
必要なパッケージだけをビルドする場合は、次のコマンドを使います。

```console
cargo build -p ond-cli --bin ond --locked
cargo build -p ond-unit --locked
```

Language Serverは`ond-lsp stdio`で起動します。\
使い方は[Language Serverの利用](docs/manual/tools/language-server.md)、テスト実行ツールは[ond-unit の使い方](docs/manual/tools/unit.md)を参照してください。

ワークスペースのテストを実行します。

```console
cargo test --workspace --locked
```

変更を完了する前の全体品質検査は、テストも含めて次のコマンドで実行します。

```powershell
pwsh -NoProfile -File tools/quality.ps1 -Profile Full
```

## ワークスペースの構成

- `crates/interface` — ツール間で共有するインターフェース型
- `crates/protocol` — コンパイラーやツール間のプロトコル
- `crates/compiler-core` — ターゲットに依存しない解析と診断
- `crates/compiler` — Kagura向けコード生成とリンク
- `crates/cli` — `ond`コマンドライン
- `crates/language-server` — `ond-lsp`
- `crates/unit` — `ond-unit`

[Ond Specifications](specs/README.md)から各仕様をたどれます。

- [Ondコマンド](specs/ond/build/commands.md) — コンパイルとリンクの入出力
- [責務](specs/ond/build/packages.md#責務) — CLIやAPIを利用する側とSDK、ローダー、実行環境の役割
- [Ond for Kagura v1](specs/ond/targets/kagura-v1/README.md) — ABIとメモリ配置

## 文書サイト

原稿は`docs/manual/`と`specs/ond/`、サイトの設定と表示の拡張は`website/`で管理します。\
サイトの初回利用時は、リポジトリのルートでOSに合ったPython仮想環境を作り、依存を導入してください。

**Windows**

```powershell
python -m venv target/website/venv
target/website/venv/Scripts/python.exe -m pip install -r website/requirements.txt
```

**Linux**

```sh
python3 -m venv target/website/venv
target/website/venv/bin/python -m pip install -r website/requirements.txt
```

サイトを生成して閲覧するときは、PowerShell 7で次を実行します。

```powershell
pwsh -NoProfile -File tools/build-docs.ps1 -Serve
```

`-Serve`を付けると`http://127.0.0.1:8000/`でサイトを閲覧できます。

## 対応範囲とライセンス

CLIの配布対象はWindows x64とLinux x86_64（glibc）です。\
macOS、ARM64、Alpine/muslは対応対象外です。\
`ond link`では呼び出し側がRAM範囲、スタック容量、正常終了後の戻り先を指定します。\
言語、ABI、MIR、Object／LinkedImage形式、Rust公開APIの後方互換性は保証されません。

[MIT License](LICENSE.md)
