# 公開interfaceと型付きwire値
<!-- ond-spec-id: conformance/cases/interface-values -->

要件は`ART-01`とし、Contract revision 14の[公開interface](../../artifacts.md#公開interface)、[wire形式](../../artifacts.md#json-wire形式)を定義元とする。

## 型付きValueの読出しと生成
<!-- ond-spec-id: conformance/interface-values/typed-values -->

共有Interface Iの全JSONは次のとおりである。\
各行は独立にIと表のValueをwire読出しし、そのValueのtyをIのtypesで解決して成立条件を検査する。\
受理行のwriter比較はValueを生成したときの正規化結果を表し、型番号はIのまま比較する。\
追加source、Object生成、machine実行はこの操作へ含めない。

```json
{"exports":{"T0":{"Global":0},"T1":{"Global":1},"T10":{"Global":10},"T11":{"Global":11},"T2":{"Global":2},"T3":{"Global":3},"T4":{"Global":4},"T5":{"Global":5},"T6":{"Global":6},"T7":{"Global":7},"T8":{"Global":8},"T9":{"Global":9}},"package":"p","types":[{"kind":"I8","methods":[],"name":null},{"kind":"U8","methods":[],"name":null},{"kind":"I16","methods":[],"name":null},{"kind":"I32","methods":[],"name":null},{"kind":"U32","methods":[],"name":null},{"kind":"F32","methods":[],"name":null},{"kind":"Bool","methods":[],"name":null},{"kind":{"Pointer":1},"methods":[],"name":null},{"kind":{"Function":{"parameters":[],"returns":[],"variadic":false}},"methods":[],"name":null},{"kind":{"Array":{"element":1,"length":2}},"methods":[],"name":null},{"kind":{"Struct":[{"embedded":false,"name":"Value","private_owner":null,"ty":1}]},"methods":[],"name":null},{"kind":{"Defined":1},"methods":[],"name":"p.Byte"}]}
```

| Case ID | Valueの全JSON | 読出し・writer期待 |
| --- | --- | --- |
| ART-01.value-i8-min | <code>{&quot;kind&quot;:{&quot;Integer&quot;:18446744073709551488},&quot;ty&quot;:0}</code> | 受理、writerは同じ値 |
| ART-01.value-i8-unextended | <code>{&quot;kind&quot;:{&quot;Integer&quot;:128},&quot;ty&quot;:0}</code> | 符号拡張不一致で拒否 |
| ART-01.value-u8-max | <code>{&quot;kind&quot;:{&quot;Integer&quot;:255},&quot;ty&quot;:1}</code> | 受理、writerは同じ値 |
| ART-01.value-u8-overflow | <code>{&quot;kind&quot;:{&quot;Integer&quot;:256},&quot;ty&quot;:1}</code> | unsigned範囲外で拒否 |
| ART-01.value-i32-minus-one | <code>{&quot;kind&quot;:{&quot;Integer&quot;:18446744073709551615},&quot;ty&quot;:3}</code> | 受理、writerは同じ値 |
| ART-01.value-i32-unextended | <code>{&quot;kind&quot;:{&quot;Integer&quot;:4294967295},&quot;ty&quot;:3}</code> | 符号拡張不一致で拒否 |
| ART-01.value-wrong-kind | <code>{&quot;kind&quot;:{&quot;Bool&quot;:true},&quot;ty&quot;:1}</code> | 整数型へのBool kindで拒否 |
| ART-01.value-nil-pointer | <code>{&quot;kind&quot;:&quot;Nil&quot;,&quot;ty&quot;:7}</code> | 受理、writerのkind=Zero |
| ART-01.value-nil-function | <code>{&quot;kind&quot;:&quot;Nil&quot;,&quot;ty&quot;:8}</code> | 受理、writerのkind=Zero |
| ART-01.value-nil-integer | <code>{&quot;kind&quot;:&quot;Nil&quot;,&quot;ty&quot;:4}</code> | 整数型へのNil kindで拒否 |
| ART-01.value-false | <code>{&quot;kind&quot;:{&quot;Bool&quot;:false},&quot;ty&quot;:6}</code> | 受理、writerのkind=Zero |
| ART-01.value-positive-zero | <code>{&quot;kind&quot;:{&quot;Float32&quot;:0},&quot;ty&quot;:5}</code> | 受理、writerのkind=Zero |
| ART-01.value-negative-zero | <code>{&quot;kind&quot;:{&quot;Float32&quot;:2147483648},&quot;ty&quot;:5}</code> | 受理、writerは同じbits |
| ART-01.value-array-element | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[1,{&quot;kind&quot;:{&quot;Integer&quot;:255},&quot;ty&quot;:1}]]},&quot;ty&quot;:9}</code> | 受理、writerは同じ値 |
| ART-01.value-array-range | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[2,{&quot;kind&quot;:&quot;Zero&quot;,&quot;ty&quot;:1}]]},&quot;ty&quot;:9}</code> | array index範囲外で拒否 |
| ART-01.value-array-child-type | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[0,{&quot;kind&quot;:{&quot;Integer&quot;:1},&quot;ty&quot;:0}]]},&quot;ty&quot;:9}</code> | 子型I8と要素型U8の不一致で拒否 |
| ART-01.value-array-duplicate | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[0,{&quot;kind&quot;:&quot;Zero&quot;,&quot;ty&quot;:1}],[0,{&quot;kind&quot;:&quot;Zero&quot;,&quot;ty&quot;:1}]]},&quot;ty&quot;:9}</code> | index重複で拒否 |
| ART-01.value-struct-range | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[1,{&quot;kind&quot;:&quot;Zero&quot;,&quot;ty&quot;:1}]]},&quot;ty&quot;:10}</code> | field index範囲外で拒否 |
| ART-01.value-aggregate-zero | <code>{&quot;kind&quot;:{&quot;Composite&quot;:[[1,{&quot;kind&quot;:{&quot;Integer&quot;:0},&quot;ty&quot;:1}]]},&quot;ty&quot;:9}</code> | 受理、writerのkind=Zero |
| ART-01.value-defined-underlying | <code>{&quot;kind&quot;:{&quot;Integer&quot;:255},&quot;ty&quot;:11}</code> | 受理、writerは同じ値 |

`ART-01.value-defined-cycle`はI.types[11].kindだけを`{"Defined":11}`へ変更し、Value={ty:11,kind:Zero}を検査して直接再帰型のerrorを期待する。\
`ART-01.value-pointer-cycle`はI.types[11].kindを`{"Defined":7}`、I.types[7].kindを`{"Pointer":11}`へ変更し、同じValueを受理する。

`ART-01.value-equivalent-child`はI.typesへ`{name:null,kind:U8,methods:[]}`をindex12として追加し、Value={ty:9,kind:Composite[[0,{ty:12,kind:Integer1}]]}を受理する。\
子ty12とelement参照1は同じU8型である。\
`ART-01.value-distinct-nominal`はI.typesへ`{name:p.OtherByte,kind:Defined(1),methods:[]}`をindex12として追加し、I.types[9].kind.Array.elementを11へ変更する。\
Value={ty:9,kind:Composite[[0,{ty:12,kind:Integer1}]]}は異なるnominal型の子として拒否する。

## 埋め込みfieldとinterface methodを持つ型
<!-- ond-spec-id: conformance/interface-values/composition -->

共有入力Cは次の公開Interfaceの全JSONである。\
各caseはCと指定した変更だけを適用した独立した入力を読出し、[公開interfaceのschemaと値条件](../../artifacts.md#公開interface)に照らして比較する。

```json
{"exports":{"Both":{"Type":4},"Wrap":{"Type":3}},"package":"p","types":[{"kind":{"Struct":[]},"methods":[],"name":null},{"kind":{"Defined":0},"methods":[],"name":"p.Item"},{"kind":{"Struct":[{"embedded":true,"name":"Item","private_owner":null,"ty":1}]},"methods":[],"name":null},{"kind":{"Defined":2},"methods":[],"name":"p.Wrap"},{"kind":{"Defined":5},"methods":[],"name":"p.Both"},{"kind":{"Interface":[{"name":"Read","private_owner":null,"signature":{"parameters":[],"returns":[],"variadic":false}},{"name":"check","private_owner":"p","signature":{"parameters":[],"returns":[],"variadic":false}}]},"methods":[],"name":null}]}
```

| Case ID | 操作 | 期待 |
| --- | --- | --- |
| ART-01.composition | Cを読み、`Wrap`のunderlying struct fieldと`Both`のunderlying interface method列を比較 | fieldの埋め込み情報はtrue、method列のkeyは順に`(Read, null)`と`(check, p)` |
| ART-01.embedding-required | Cのfieldから`embedded`を削除し読出し | 必須fieldの欠落で拒否 |
| ART-01.interface-nil | Cを使い、Valueとして`{"kind":"Nil","ty":4}`を読出し | nilを受理。writerのkindはZero |

## 可変長Signature
<!-- ond-spec-id: conformance/interface-values/variadic-signature -->

各行では次の公開Interface Sに記載の変更だけを適用し、Interfaceのwire読出しと型参照の成立条件を比較する。

```json
{"exports":{"Take":{"Function":{"parameters":[1],"returns":[],"variadic":true}}},"package":"p","types":[{"kind":"I32","methods":[],"name":null},{"kind":{"Slice":0},"methods":[],"name":null}]}
```

| Case ID | 操作 | 期待 |
| --- | --- | --- |
| ART-01.variadic-signature | Sを読み、`Take`のSignatureを比較 | `variadic=true`かつ末尾parameter型が`[]i32` |
| ART-01.variadic-flag-required | SのSignatureから`variadic`を削除 | 必須fieldの欠落で拒否 |
| ART-01.variadic-slice-required | SのSignatureの`parameters`を`[0]`と`[]`へ別々に変更 | どちらも可変長parameter型の条件違反で拒否 |

## 実行rootの論理package所属
<!-- ond-spec-id: conformance/interface-values/executable-root-package -->

要件は`PKG-01`、`ART-01`、`HASH-01`とし、[実行rootの論理path](../../language/v1/names-and-scopes.md#packageとimport)、[成果物schema](../../artifacts.md#packageartifactとcompilationmanifest)、[宣言identity](../../build/cache.md#意味型と定数の正規化)を適用する。\
独立projectのmanifest全文は次の内容とし、LF区切り・末尾LFありとする。

```toml
[project]
name = "p"
[link]
startup = "external"
stack-size = 0x100000
[link.ram]
base = 0x10002000
size = 0x03ffe000
[link.exit]
mode = "jump"
address = 0x10000000
```

依存project、既存cacheは持たず、次のfileをUTF-8、LF、各末尾LFありで置く。\
project rootをcwdとして`ond compile .`を実行する。

`main.ond`:

```ond
package main
type Root struct{secret:u8}
var Global:u8
func Id(x:u8)->u8{return x}
func main(){Global=Id(1)}
```

| Case ID | 操作と比較対象 | 期待 |
| --- | --- | --- |
| PKG-01.root-logical-normal | compileし、rootのPackageArtifact、Interface、DebugObject、CompilationManifest.ArtifactRef、PackageBuildInput、Generation.interfaceのpackage、NominalIdと非公開fieldのprivate_owner、main内の定数1のownerにあるDeclarationId.package、Objectの通常function/global symbol、ProgramMetadata.entry_symbolを比較 | 論理package fieldはすべてp、nominal名はp.Root、Root.secretのprivate_ownerはp、mainのDeclarationId.packageはp、通常symbolはmain.mainとmain.Global、entry_symbolはmain.main |

## 64 bit数値と固定小数点のValue
<!-- ond-spec-id: conformance/interface-values/wide-numeric -->

各行は独立projectとし、`package main`、表の宣言、`func main(){}`をLFで区切り末尾LFを付け、main.ondへ置く。\
manifestは[共通case契約](./README.md#入力と期待結果の読み方)を使う。\
Coreと公開interface生成は受理し、export `Value` が参照する型のKindと、Value.kindのcanonical JSON bytesを比較する。\
表のValue.kindを読出し直した場合に、同じ値を再encodeできることも比較する。

| 宣言 | 型のKind | Value.kind |
| --- | --- | --- |
| `const Value:u64=18446744073709551615` | `"U64"` | `{"Integer":18446744073709551615}` |
| `const Value:i64=-9223372036854775808` | `"I64"` | `{"Integer":9223372036854775808}` |
| `const Value:f64=0.1` | `"F64"` | `{"Float64":4591870180066957722}` |
| `const Value:f64=-0.0` | `"F64"` | `{"Float64":9223372036854775808}` |
| `const Value:f64=0.0` | `"F64"` | `"Zero"` |
| `const Value:q16=-0.5` | `"Q16"` | `{"Fixed16":4294934528}` |
| `const Value:q32=-0.5` | `"Q32"` | `{"Fixed32":18446744071562067968}` |
| `const Value:q32=0.0` | `"Q32"` | `"Zero"` |

`{"Float64":18446744073709551615}`はf64のNaN payloadとしてreadとwriteで正確な整数bitsを保持する。\
`{"Float64":18446744073709551616}`はpayloadの範囲外となり、wire読出しで拒否する。
