# 可変長呼出しとswitchの適合case
<!-- ond-spec-id: conformance/cases/variadic-and-switch -->

Ond Language v1、target `kagura-v1`、ABI `ond-kagura-v4`を適用する。\
独立projectのmanifest、source復元、各phaseの初期状態と結果比較は[共通case契約](./README.md#入力と期待結果の読み方)に従う。\
表中の各入力は`package main`、入力欄の宣言、`main`関数をこの順でLF区切り・末尾LFありで配置した`main.ond`とする。\
`main`関数はKagura実行caseでは以下のtemplate、MemoryVm実行caseでは`func main(){ _ = test }`、Core拒否caseでは`func main(){}`とする。

## 可変長呼出し
<!-- ond-spec-id: conformance/variadic-and-switch/calls -->

適用要件は`CALL-03`、定義元は[宣言](../../language/v1/declarations.md#可変長parameter)、[静的引数検査](../../language/v1/static-checking.md#関数呼出し)、[引数の受渡し](../../language/v1/runtime-behavior.md#関数呼出し)、[型同一性](../../language/v1/types.md#型同一性)である。

Kagura実行caseはCore受理後、[Kagura共通実行契約](./kagura-integers.md)のbuild、初期状態、停止条件で走らせる。\
INPUT wordをすべて0とし、正常終了通知とOUTPUTの先頭N wordを比較する。\
Nは表の期待word数で、次の`main`の`RESULTS`は`r0`から`r(N−1)`までの名前のコンマ区切り列、`STORES`は各`i`が0から`N−1`までの昇順に`output[i] = ri;`を連結した文列である。

```ond
func main() {
    RESULTS := test()
    unsafe {
        var output = 536871168 as raw *u32
        STORES
    }
}
```

| Case ID | 入力 | Phaseと期待 |
| --- | --- | --- |
| `CALL-03.ordered-pack` | <code>var trace:u32<br>func step(x:u32)-&gt;u32 {trace=trace*10+x; return x}<br>func take(fixed:u32, values:...u32)-&gt;(u32,u32,u32,u32) {return fixed,len(values),cap(values),values[0]*10+values[1]}<br>func test()-&gt;(u32,u32,u32,u32,u32) {a,b,c,d:=take(step(1),step(2),step(3)); return trace,a,b,c,d}</code> | Kagura正常終了。OUTPUTは`[123, 1, 2, 2, 23]` |
| `CALL-03.zero-and-fresh` | <code>func take(values:...u32)-&gt;[]u32 {return values}<br>func test()-&gt;(u32,u32,u32,u32) {empty:=take(); a:=take(1); b:=take(2); b[0]=3; return len(empty),cap(empty),a[0],b[0]}</code> | Kagura正常終了。OUTPUTは`[0, 0, 1, 3]` |
| `CALL-03.spread-shares-view` | <code>type Numbers []u32<br>func write(values:...u32)-&gt;(u32,u32) {values[0]=9; return len(values),cap(values)}<br>func test()-&gt;(u32,u32,u32,u32) {s:=[]u32{1,2,3}; a,b:=write((s[1:3] as Numbers)...); return s[0],s[1],a,b}</code> | Kagura正常終了。OUTPUTは`[1, 9, 2, 2]` |
| `CALL-03.lambda-type` | <code>func test()-&gt;u32 {var f:func(...u32)-&gt;u32=func(values:...u32)-&gt;u32{return len(values)}; return f(4,5,6)}</code> | Kagura正常終了。OUTPUTは`[3]` |
| `CALL-03.method-and-interface` | <code>type Reads interface {Read (...u32)-&gt;u32;}<br>type Counter struct {}<br>func (c:Counter) Read(values:...u32)-&gt;u32 {return len(values)}<br>func test()-&gt;(u32,u32) {var c:Counter; var reads= c as Reads; return c.Read(1),reads.Read(1,2)}</code> | Kagura正常終了。OUTPUTは`[1, 2]` |
| `CALL-03.missing-fixed` | <code>func take(fixed:u32, values:...u32) {}<br>func test() {take()}</code> | Core拒否。`take()`で固定parameterに対応するargumentが欠落 |
| `CALL-03.mixed-tail` | <code>func take(values:...u32) {}<br>func test() {take(1, []u32{2}...)}</code> | Core拒否。`take(1, []u32{2}...)`の末尾に個別要素と展開が共存 |
| `CALL-03.spread-element-identity` | <code>type Item u32<br>func take(values:...u32) {}<br>func test(s:[]Item) {take(s...)}</code> | Core拒否。`s...`の要素型`Item`が要求型`u32`と異なる |
| `CALL-03.function-type-identity` | <code>func take(values:...u32) {}<br>func test() {var f:func([]u32)=take; _=f}</code> | Core拒否。初期化式`take`の関数型と変数の関数型で可変長parameterの有無が異なる |
| `CALL-03.interface-method-identity` | <code>type Reads interface {Read (...u32);}<br>type Fixed struct {}<br>func (f:Fixed) Read(values:[]u32) {}<br>func test() {_ = Fixed{} as Reads}</code> | Core拒否。`as Reads`のmethod要件と実装の可変長parameterの有無が異なる |

## Switch
<!-- ond-spec-id: conformance/variadic-and-switch/switch -->

適用要件は`FLOW-04`、定義元は[switch](../../language/v1/statements.md#switch)、[scope](../../language/v1/names-and-scopes.md#scopeとshadowing)、[静的経路](../../language/v1/static-checking.md#文)とする。

| Case ID | 入力 | Phaseと期待 |
| --- | --- | --- |
| `FLOW-04.labels-and-fallback` | <code>var count:u32<br>func once(x:u32)-&gt;u32 {count++; return x}<br>func test(x:u32)-&gt;(u32,u32) {<br>    var out:u32<br>    switch once(x) {<br>    case 1, 2:<br>        out=7<br>        fallthrough<br>    default:<br>        out+=10<br>    case 4:<br>        out=2<br>    }<br>    return count,out<br>}</code> | MemoryVm受理。`main.test([2]) -> [1, 17]`、`main.test([3]) -> [1, 10]`、`main.test([4]) -> [1, 2]` |
| `FLOW-04.loop-targets` | <code>func test()-&gt;u32 {<br>    var sum:u32<br>    for i:=0; i&lt;4; i++ {<br>        switch i {<br>        case 0:<br>            continue<br>        case 2:<br>            break<br>        default:<br>            sum+=10<br>        }<br>        sum++<br>    }<br>    return sum<br>}</code> | MemoryVm受理。`main.test([]) -> [11]` |
| `FLOW-04.terminal-fallthrough` | <code>func test(x:bool)-&gt;u32 {<br>    switch x {<br>    case true:<br>        fallthrough<br>    default:<br>        return 7<br>    }<br>}</code> | MemoryVm受理。`main.test([0]) -> [7]`、`main.test([1]) -> [7]` |
| `FLOW-04.duplicate-folded` | <code>func test(x:u32) {switch x {case 1+2:; case 3:}}</code> | Core拒否。`1+2`と`3`の定数値が同じ |
| `FLOW-04.duplicate-zero` | <code>func test(x:f32) {switch x {case -0.0:; case 0.0:}}</code> | Core拒否。`-0.0`と`0.0`は同じ値として比較される |
| `FLOW-04.nonconstant` | <code>func test(x:u32) {switch x {case x:}}</code> | Core拒否。`case x`の`x`が定数式ではない |
| `FLOW-04.label-type` | <code>func test(x:u32) {switch x {case 1 as i32:}}</code> | Core拒否。`1 as i32`の型が検査式の`u32`と異なる |
| `FLOW-04.duplicate-default` | <code>func test(x:u32) {switch x {default:; default:}}</code> | Core拒否。2個目の`default`で節が重複 |
| `FLOW-04.final-fallthrough` | <code>func test(x:u32) {switch x {default: fallthrough;}}</code> | Core拒否。`fallthrough`の後に節がない |
| `FLOW-04.nested-fallthrough` | <code>func test(x:u32) {switch x {case 1: if true {fallthrough;}; default:}}</code> | Core拒否。`fallthrough`が節の直下にない |
| `FLOW-04.clause-scope` | <code>func test(x:u32) {switch x {case 1: local:=2; fallthrough; default: _=local;}}</code> | Core拒否。`default`内の`local`が未解決 |
| `FLOW-04.switch-does-not-bind-break` | <code>func test(x:u32) {switch x {default: break;}}</code> | Core拒否。`break`の対象となる`for`がない |
