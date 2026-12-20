# インストール

## Windowsインストーラーで導入する

[GitHub Releases](https://github.com/SUPER-SHRINE/ond/releases)から利用する版の`ond-<version>-windows-x86_64-setup.exe`を取得してください。\
0.7.1のインストーラー名は`ond-0.7.1-windows-x86_64-setup.exe`です。

install後は新しいPowerShellまたはterminalを開き、`ond --help`でusageが表示されることを確認してください。\
Windows installerではcompilerとLanguage Serverに加え、Ond unit test runner（`ond-unit`）も導入します。

### アップデート
新版installerを実行すると既存installを更新できます。\
前回の配置先とPATH設定が引き継がれますが、更新時に変更できます。\
更新前にOnd、Ond Language Server、Ond unit test runner、およびそれらを使用するeditorを閉じてください。

### 削除
Ondを削除するには、Windowsの設定からOndをアンインストールします。\
installerが追加したPATH項目も削除されます。

## Linux向けバイナリで導入する

Linux x86_64（glibc）向けの配布アーカイブは[GitHub Releases](https://github.com/SUPER-SHRINE/ond/releases)から取得できます。\
利用する版の`ond-<version>-linux-x86_64.tar.gz`を選んでください。\
0.7.1のアーカイブ名は`ond-0.7.1-linux-x86_64.tar.gz`です。

archive内の`ond`、`ond-lsp`、および`ond-unit`を取り出し、PATHの通った`/usr/local/bin`へ配置します。\
以下の例ではversionに合わせてarchive名と作業directoryを読み替えてください。

```sh
mkdir -p ond-0.7.1
tar -xzf ond-0.7.1-linux-x86_64.tar.gz -C ond-0.7.1
sudo install -m 755 ond-0.7.1/ond ond-0.7.1/ond-lsp ond-0.7.1/ond-unit /usr/local/bin/
ond --help
```

`ond --help`でusageが表示されれば準備完了です。\
[ond-unit の使い方](../tools/unit.md)と[Language Serverの利用](../tools/language-server.md)も参照してください。

## Sourceからbuild

### 用意するもの

repositoryが指定するRust toolchainを使います。\
[`rust-toolchain.toml`](../../../rust-toolchain.toml)にはchannel `1.91.1`と`rustfmt`、`clippy` componentが記載されています。\
Rustupでそのtoolchainを利用できる状態にしてください。

### CLIとツールをbuildする

repository rootで次を実行します。

```console
cargo build --workspace --locked
```

Windows PowerShellではbuild結果のdirectoryをPATHへ追加します。

```powershell
$env:PATH = "$(Get-Location)\target\debug;$env:PATH"
ond --help
```

Unix系shellでは次のようにします。

```sh
export PATH="$PWD/target/debug:$PATH"
ond --help
```

### 確認結果

`ond --help`がusageを表示して終了すれば準備完了です。\
Windowsでは`target/debug/ond.exe`、`ond-lsp.exe`、`ond-unit.exe`が、Unix系では`target/debug/ond`、`ond-lsp`、`ond-unit`が作成されます。

CLIのsubcommandと引数は[CLI仕様](../../../specs/ond/build/commands.md)を参照してください。
