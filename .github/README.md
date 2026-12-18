# Ond

Ondは、CPUの計算とメモリの読み書きで機器を動かす、Kagura v1向けのプログラミング言語です。

[ユーザー向けドキュメント](https://super-shrine.github.io/ond/docs/manual/) · [言語ツアー](https://super-shrine.github.io/ond/docs/manual/#言語ツアー)

## インストール

Windows x64とLinux x86_64（glibc）向けの配布物は[GitHub Releases](https://github.com/SUPER-SHRINE/ond/releases)から入手できます。\
具体的な導入手順は[インストール](https://super-shrine.github.io/ond/docs/manual/getting-started/installation/)を参照してください。

## 最初のプログラム

Ondを導入したら、空のフォルダで次を実行します。

```console
ond init
ond compile .
ond link --project .
```

`ond init`で`ond.toml`と`main.ond`が作られます。\
`main.ond`を編集した後は、後半の2コマンドで再ビルドできます。

実行ファイルは`.ond/target/a.bin`に作られます。\
実行にはKagura VMが必要です。

詳しい例は[最初のプログラム](https://super-shrine.github.io/ond/docs/manual/getting-started/first-program/)と[ビルドと起動の手順](https://super-shrine.github.io/ond/docs/manual/getting-started/build-and-launch/)を参照してください。

## 開発ツール

- [ond-unit の使い方](https://super-shrine.github.io/ond/docs/manual/tools/unit/)
- [Language Serverの利用](https://super-shrine.github.io/ond/docs/manual/tools/language-server/)
- [VS Code拡張](https://github.com/SUPER-SHRINE/ond-vscode-extension/blob/main/README.md)

[開発者向けREADME](https://github.com/SUPER-SHRINE/ond/blob/main/README.md) · [MIT License](https://github.com/SUPER-SHRINE/ond/blob/main/LICENSE.md)
