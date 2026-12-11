# Language Server command
<!-- ond-spec-id: tools/language-server/specification -->

本仕様は`ond-lsp`のcommand line entry pointとprocess入出力契約を定める。\
role文脈に応じた補完と診断は[Language v1のLSP契約](../language/v1/roles.md#lspの補完と診断)、project構成の解決は[project role契約](../build/roles.md)、解析結果の再利用は[build cache契約](../build/cache.md)を定義元とする。

## Command
<!-- ond-spec-id: tools/language-server/command -->

`ond-lsp`は次のcommandを受理する。

```text
ond-lsp [stdio]
ond-lsp inspect-project <project-dir|ond.toml>
ond-lsp help
ond-lsp --help
ond-lsp -h
```

argumentがない場合と`stdio`を指定した場合は、同じstdio serverを起動する。\
`inspect-project`は指定されたproject directoryまたは`ond.toml`を読み込み、解決したproject root、manifest path、package数、source file数をstdoutの各行に出力する。\
help commandはusageをstdoutへ出力する。\
それ以外のcommandはerrorとusageをstderrへ出力する。

## Process input and exit
<!-- ond-spec-id: tools/language-server/process-input-and-exit -->

stdio serverはLanguage Server Protocol messageを標準入力から読み、protocol応答と診断通知を標準出力へ書く。\
動作ログとprocess起動・transport errorは標準エラー出力へ書く。\
正常完了はexit code `0`とする。\
commandの解釈失敗、`inspect-project`のproject読込失敗、stdio serverのmessage読込失敗、またはrequestのerror応答の出力失敗は、exit code `1`でprocessを終了する。\
stdio serverはproject解析の診断を通知した後もmessage受付を継続する。\
requestの処理失敗はerror応答、notificationの処理失敗は標準エラー出力へ報告し、報告後はmessage受付を継続する。\
stdio serverはmessage境界で標準入力がEOFになった場合に正常終了する。

## Document formatting
<!-- ond-spec-id: tools/language-server/document-formatting -->

初期化応答の`documentFormattingProvider`を`true`とする。\
`textDocument/formatting`は開いている対象documentの現在のbufferに[ソース整形規則](../build/commands.md#ソース整形規則)を適用する。\
書式はこの規則で固定し、requestの整形optionに依存しない。

整形により内容が変わる場合は、UTF-16位置でdocument全体を指定する一つの`TextEdit`を返す。\
内容が一致する場合は空の配列、対象bufferが開かれていない場合または構文errorの場合は`null`を返す。

## Local binding hover
<!-- ond-spec-id: tools/language-server/local-binding-hover -->

Project内のlocal variableまたはparameterを示すhoverは、既存の型表示の後に`エスケープ解析: <placement>`を表示する。`<placement>`は`stack`、`GC heap`、`ー`のいずれかとする。宣言と同じbindingを参照する位置では同じplacementを表示する。

placementは、現在のproject source、dependency inputs、およびrole contextで検証したMIRに対するKagura backendのlocal binding配置を示す。現在の検証結果から配置を得られない場合、またはbindingがstorage slotを持たない場合は`ー`を表示する。standalone fileではplacement行を表示しない。

この表示はlocal bindingのescape placementを示し、target frame容量の検証結果を示さない。struct field、pointee、temporary valueのplacementは表示対象に含めない。
