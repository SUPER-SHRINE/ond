# 成果物・build・linkの契約case
<!-- ond-spec-id: conformance/cases/artifact-contracts -->

適用版はOnd v1、Kagura v1、artifact Contract revision 14とする。\
各caseは他caseから独立した入力を持ち、byte列を明記した行はBOM/末尾LFなしとする。\
操作が型のwire読出しである場合は、その型のschemaと値条件を比較し、link・source実行の追加成功を意味しない。\
error行は操作の失敗、link行は[CLI失敗契約](../../build/commands.md#入出力と失敗時)のlink errorを比較する。

## 閉schemaと値表現
<!-- ond-spec-id: conformance/artifact-contracts/wire -->

要件は`ART-01`、定義元は[wire](../../artifacts.md#json-wire形式)、[artifact型表](../../artifacts.md#packageartifactとcompilationmanifest)、[版の互換条件](../../artifacts.md#版識別と互換条件)とする。\
共有入力Aは次のPackageArtifactの全JSON bytesである。

```json
{"build_id":"1111111111111111111111111111111111111111111111111111111111111111","compiler_id":"0000000000000000000000000000000000000000000000000000000000000000","contract":{"abi":"ond-kagura-v4","revision":14,"target":"kagura-v1"},"debug":{"functions":[],"package":"sample","ranges":[]},"dependencies":{},"imports":[],"initializer":null,"interface":{"exports":{},"package":"sample","types":[]},"object":{"name":"diagnostic","relocations":[],"sections":[],"symbols":[]},"package":"sample"}
```

| Case ID | 操作・入力 | 期待 |
| --- | --- | --- |
| ART-01.closed.accept | AをPackageArtifactとして読む | 受理 |
| ART-01.previous-revision | Aのcontract.revisionだけを13に変えてPackageArtifactとして読む | Contract revisionの不一致で拒否 |
| ART-01.previous-abi | Aのcontract.abiだけを`ond-kagura-v3`に変えてPackageArtifactとして読む | ABIの不一致で拒否 |
| ART-01.required-null | Aからinitializer fieldを削除して読む | 必須field欠落のerror |
| ART-01.unknown-nested | A.objectへextra:0を追加して読む | 未知fieldのerror |
| ART-01.escape-summary-v1 | Aへ <code>"escape_summary":{"version":1,"noescape":{"sample.Borrow":[0,2]}}</code> を追加し、PackageArtifactのwireとして読む | 受理。version=1とsymbol・index列を保持 |
| ART-01.escape-summary-v2 | Aへ <code>"escape_summary":{"version":2,"noescape":{"sample.Borrow":[0,2]}}</code> を追加し、PackageArtifactのwireとして読む | 受理。version=2とsymbol・index列を保持 |
| ART-01.escape-summary-shape | Aのescape_summaryを <code>{"version":1}</code>、<code>{"version":1,"noescape":{},"extra":0}</code>、<code>{"version":1,"noescape":{"sample.Borrow":[2,2]}}</code>、<code>{"version":1,"noescape":{"sample.Borrow":[2,0]}}</code>、<code>{"version":1,"noescape":{"":[]}}</code> としてそれぞれ読む | version 1のfield・index順・名前条件違反で拒否 |
| ART-01.escape-summary-v2-shape | ART-01.escape-summary-shapeの入力のversionを2に置き換え、同じ操作を行う | version 2のfield・index順・名前条件違反で拒否 |
| ART-01.escape-summary-unknown | Aへ <code>"escape_summary":{"version":3,"noescape":["future"],"extra":0}</code> を追加し、PackageArtifactのwireとして読む | 受理。escape解析にはsummaryの内容を使わない |
| ART-01.duplicate-decoded-key | Contractとして <code>{"revision":14,"\u0072evision":14,"target":"kagura-v1","abi":"ond-kagura-v4"}</code> を読む | decode後の重複keyのerror |
| ART-01.composite-tuple | ValueKindとして <code>{"Composite":[[0,{"ty":0,"kind":"Zero"}]]}</code> を読む | tuple長2として受理（Value型参照の所属検査は別操作） |
| ART-01.composite-arity | ValueKindとして <code>{"Composite":[[0]]}</code> を読む | tuple長違反のerror |
| ART-01.enum-case | SectionKindとして <code>"text"</code> を読む | variant綴り違反のerror |
| ART-01.u32-overflow | u32として <code>4294967296</code> を読む | 範囲error |
| ART-01.integer-spelling | u32として <code>1.0</code>、<code>1e0</code>、<code>-0</code> を別々に読む | 各々整数表記error |
| ART-01.base64 | bytesとして <code>""</code>、<code>"TQ=="</code>、<code>"TWE="</code>、<code>"TWFu"</code> を別々に読む | hex bytesが順に空、4d、4d61、4d616e |
| ART-01.base64-reject | bytesとして <code>"TQ"</code>、<code>"TR=="</code>、<code>"TQ==\n"</code> を別々に読む | padding、pad bits、whitespaceの各error |

## Canonical JSONとhash
<!-- ond-spec-id: conformance/artifact-contracts/hashes -->

要件は`HASH-01`、定義元は[canonical JSON](../../build/cache.md#canonical-json)と[公開識別子](../../build/cache.md#公開識別子)とする。\
各入力値をcanonical化し、得たbytesとSHA-256の小文字hexを比較する。

| Case ID | 入力値 | canonical UTF-8 hex | SHA-256 |
| --- | --- | --- | --- |
| HASH-01.empty-object | 空object | 7b7d | 44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a |
| HASH-01.string-escapes | a値=BS,TAB,LF,FF,CR,NUL,U+001F,quote,backslash,slashの順のstring、z値=u64最大、あ値=éのobject | 7b2261223a225c625c745c6e5c665c725c75303030305c75303031665c225c5c2f222c227a223a31383434363734343037333730393535313631352c22e38182223a22c3a9227d | 4de8ae025c8158e7530835967808cff223b8a64ce8126d19d1898c201256ad36 |
| HASH-01.scalar-key-order | key U+E000→0、key U+1F600→1のobject | 7b22ee8080223a302c22f09f9880223a317d | a712a1804e0980b85da1fbebfb21070144773d51ac011435af287d757b3e7dc5 |

`HASH-01.file-bytes`はAをBOM/末尾LFなしで保存した487byteと、Aの末尾にLFを1byte追加した488byteを別fileとする。\
content_hashは順に`0bbc1a7784d7da36a1ad495f4654a03e5130e7c6beb97576102e8ecf9283f2ab`、`b1ed71497c4b382b71a6707fe0fb90d7b3dafac91ab4578abe2f91e784f40cf4`と比較する。\
JSON値の一致を理由に同じbytesへ再encodeして比較しない。

## Manifest path
<!-- ond-spec-id: conformance/artifact-contracts/manifest -->

要件は`ART-01`、定義元は[参照整合](../../artifacts.md#manifest読出しと参照整合)とする。\
path解決操作の初期cwdを`/work/run`、file manifestを`/work/build/app.ondbuild`とする。\
Windows runnerはこの絶対directory構造を同じ相対関係の専用rootへ対応づける。

| Case ID | 入力 | 期待解決先 |
| --- | --- | --- |
| ART-01.path-file | file manifest、ArtifactRef.path=cache/a.ondpkg | /work/build/cache/a.ondpkg |
| ART-01.path-stdin | stdin manifest、ArtifactRef.path=cache/a.ondpkg | /work/run/cache/a.ondpkg |
| ART-01.path-absolute | いずれのmanifestでもArtifactRef.path=/work/shared/a.ondpkg | /work/shared/a.ondpkg |

## LinkPlan、symbol、短距離patch
<!-- ond-spec-id: conformance/artifact-contracts/linking -->

要件は`LINK-01`、定義元は[linking](../../linking.md)と[symbol集合](../../artifacts.md#linkplanとlinkedimage)とする。\
共有LinkPlan Lの論理値を次の記法で表す。\
この節は配置済みTextの先頭addressを4096に指定したsymbol・patch計算の個別検査であり、ONDXの生成やLinkPlanのJSON wire読出しを操作へ含めない。

```json
{"read_only":null,"memory_base":4096,"memory_size":65536,"stack_size":8192,"entry_symbol":"main.main","heap_base_symbol":"heap","stack_bottom_symbol":"bottom"}
```

共有Object Oはname="input"、Text section（alignment=4、memory_size=12、dataのhexは後述）、symbol列は次の2定義、relocation列はcase指定の1件とする。

```json
[{"name":"main.main","binding":"Exported","kind":"Function","section":"Text","offset":0,"size":4},{"name":"target","binding":"Exported","kind":"Function","section":"Text","offset":8,"size":4}]
```

| Case ID | O.Textのdata hexとrelocation | 期待 |
| --- | --- | --- |
| LINK-01.call16 | 34 12 00 cf 00 00 00 00 00 00 00 00。relocation={section:Text,offset:0,kind:Call16,target:target,addend:0} | site address4096、target4104、d=1、patch後先頭4byte=01 00 00 cf |
| LINK-01.jump16 | aa aa 20 c0 00 00 00 00 00 00 00 00。同relocationのkindだけJump16 | patch後先頭4byte=01 00 20 c0 |
| LINK-01.call-opcode-reject | 34 12 00 bf 00 00 00 00 00 00 00 00。Call16 relocation | JZ入力形違反のlink error |
| LINK-01.ram-end-align | call16のO、L.memory_sizeだけ65538 | RAM_ENDのalignment違反でlink error |
| LINK-01.word-ram-end | call16のO、L.memory_sizeだけ65540 | link成功、stack_top69636、stack_bottom61444 |
| LINK-01.four-byte-stack | call16のO、L.stack_sizeだけ4 | link成功、stack_top69632、stack_bottom69628、予約全4byteを保持 |

Oのrelocationを空、Text dataを12byteのzero、追加symbolを`{name:hidden,binding:Local,kind:Object,section:Text,offset:4,size:4}`とした`LINK-01.local-hidden`はlink成功し、symbolsが`{main.main:4096,target:4104,heap:4108,bottom:61440}`だけであることを比較する。\
この操作はlinkだけであり、machine起動とstackframe実行を行わない。

## Interface tableのpatch
<!-- ond-spec-id: conformance/artifact-contracts/interface-tables -->

要件は`LINK-01`、定義元は[Interface tableのlink](../../linking.md#interface-tableのlink)とする。\
前節のLinkPlan Lを使い、Objectは以下のJだけを与える。\
`P`はU+0001と`ond.interface.`を連結した文字列、記号`T`、`A`、`K`、`M`は以下の名前とする。

| 記号 | 名前 |
| --- | --- |
| T | `P + "table.example"` |
| A | `P + "adapter.example.0"` |
| K | `P + "selector.52656164."` |
| M | `P + "selector.5772697465."` |

Jのnameは`sample`、Text sectionはalignment 4、memory_size 12、12 byteすべてzeroとし、Rodata sectionはalignment 4、memory_size 12、dataは`01 00 00 00 00 00 00 00 00 00 00 00`とする。\
symbolは次の3定義を持つ。\
relocationは、`Text`のoffset 4から`M`、`Rodata`のoffset 4から`K`、`Rodata`のoffset 8から`A`を参照する各1件の`Abs32`とし、いずれもaddend 0とする。

| symbol | binding | kind | section | offset | size |
| --- | --- | --- | --- | ---: | ---: |
| `main.main` | Exported | Function | Text | 0 | 4 |
| A | Local | Function | Text | 8 | 4 |
| T | Local | Object | Rodata | 0 | 12 |

| Case ID | 入力変更 | 期待 |
| --- | --- | --- |
| LINK-01.interface-table | 変更なし | link成功。Textのoffset 4はu32=4124。Rodataはaddress 4108からu32列`[1, 4120, 4104, 0, 0]`。公開symbol `K=4120`、`M=4124` |
| LINK-01.interface-count | Rodataの最初のwordを2に変更 | table sizeと件数の不一致でlink error |
| LINK-01.interface-addend | Rodataのoffset 4のaddendを4に変更 | selector slotのaddend違反でlink error |
| LINK-01.interface-adapter | Rodataのoffset 8のtargetを`main.main`に変更 | 対応するlocal adapter以外への参照でlink error |
| LINK-01.interface-selector | Rodataのoffset 4のtargetを`P + "selector.6a."`に変更 | 非公開名にownerを指定せずlink error |

次のcaseではJのTextを36 byteに延長し、offset 12からlittle-endianのu32列`[0xcf000000, 0xc0000004, 0, 0, 0, 0]`を置く。\
`Text`のoffset 12からAへのaddend 0の`CallSlot`を追加したObjectをCとする。

| Case ID | 入力変更 | 期待 |
| --- | --- | --- |
| LINK-01.interface-adapter-call | C | link成功。Textのoffset 12はu32=`0xcf00fffe`。Rodataはaddress 4132からu32列`[1, 4144, 4104, 0, 0]` |
| LINK-01.interface-adapter-call-addend | Cの追加relocationのaddendを4に変更 | adapterへの`CallSlot`のaddend違反でlink error |
| LINK-01.interface-adapter-call-kind | Cの追加relocationのkindを`Call16`に変更 | table外からのadapter参照のkind違反でlink error |
| LINK-01.interface-adapter-call-unlisted | Cの追加relocationのtargetを`P + "adapter.example.1"`に変更し、Aと同じ属性・配置でその名前を持つLocal symbolを追加 | tableの組に含まれないadapterの参照でlink error |

## Git lock v2
<!-- ond-spec-id: conformance/artifact-contracts/git-lock -->

要件は`DEP-01`、定義元は[lock v2](../../build/packages.md#git依存lock-v2)とする。\
lock読出しの共有入力Kは次の全文である。

```toml
version = 2
[[package]]
owner = "app"
name = "math_dep"
git = "https://example.invalid/math.git"
rev = "release"
commit = "0123456789012345678901234567890123456789"
```

| Case ID | 操作・初期状態 | 期待 |
| --- | --- | --- |
| DEP-01.schema | Kをlock schemaとして読む | 受理。例示commitの実在をこの操作では要求しない |
| DEP-01.zero-edges | version=2とpackage=[]だけのlockを読む | Git edge0件の受理 |
| DEP-01.identity-reuse | 必要Git edge=(app,math_dep,上記URL,rev release)とKの要求同一性を照合 | lock entryの対応と要求一致を受理 |
| DEP-01.rev-change | 同じ初期状態で要求revだけnextへ変更しKを照合 | 要求不一致error |
| DEP-01.missing-edge | 同じ必要edgeに対し空package列を照合 | 必要entry欠落error |
| DEP-01.extra-edge | 必要Git edge0件に対しKを照合 | 余剰entry error |
| DEP-01.version-one | K.versionだけ1へ変更しschema読出し | version不一致error |

これらの操作はschemaと必要edgeに対する要求同一性の照合を対象とし、repositoryのcommit読取りはこのcase群の操作へ含めない。\
commitの存在・解決可能性の検査は[lock本文](../../build/packages.md#git依存lock-v2)の規範に従う。
