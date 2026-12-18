# Operator解決と代入の契約case
<!-- ond-spec-id: conformance/cases/operator-contracts -->

[共通case契約](./README.md#入力と期待結果の読み方)のOnd v1、manifest、fresh初期状態を使う。\
入力欄は`main.ond`全文であり、Core拒否行は共通case契約に従いsourceに対応する原因位置とcompile失敗を比較する。\
MemoryVm行は受理後、各行のargument列（省略時[]）でmain.observeを1回呼び返値列を比較する。\
規範定義元は[operator](../../language/v1/expressions.md#user-defined-operator)、[代入](../../language/v1/statements.md#静的成立条件)、[const適格性](../../language/v1/declarations.md#宣言)とする。

| Case ID | 要件 | main.ond全文 | 操作・期待 |
| --- | --- | --- | --- |
| `OP-01.custom-before-inherited-builtin` | `OP-01` | <code>package main<br>type Number i32<br>operator (self: Number) +(_: Number) -&gt; bool { return true }<br>func observe() -&gt; bool { return (1 as Number) + (2 as Number) }<br>func main() {_ = observe }<br></code> | MemoryVm: main.observe([]) -> [1] |
| `OP-01.custom-result-context-reject` | `OP-01` | <code>package main<br>type Number i32<br>operator (self: Number) +(rhs: Number) -&gt; bool { return true }<br>func observe() -&gt; Number { return (1 as Number) + (2 as Number) }<br>func main() {}<br></code> | Core: compile error。選択済みcustom結果boolと要求Numberが不一致 |
| `OP-01.custom-one-result-declaration` | `OP-01` | <code>package main<br>type Number i32<br>operator (self: Number) +(rhs: Number) {}<br>func main() {}<br></code> | Core: compile error。未使用でもresult数0は不成立 |

構文flowの条件は[static-flow](./static-flow.md)の既存caseを同じID・入力・可否で比較する。\
特に条件省略loop、定数conditionを持つif/for、return/continue/内側終端loop後のbreakを、[静的成立条件](../../language/v1/statements.md#静的成立条件)から判定する。

## Custom parameter文脈とliteral
<!-- ond-spec-id: conformance/operator-contracts/contextual-literals -->

各行は次のtemplateのPARAM、RESULT、EXPRを置換した独立projectとし、共通manifestを使う。Core拒否は原因の型/範囲不成立、MemoryVmはfresh状態のmain.observe([])を比較する。要件はOP-01であり、定義元は[operatorの文脈型付け](../../language/v1/expressions.md#user-defined-operator)である。

```ond
package main
type N i32
operator (self:N) +(_:PARAM)->bool{return true}
func observe()->RESULT{n:=2 as N;return EXPR}
func main(){ _ = observe }
```

| Case ID | PARAM | RESULT | EXPR | 操作・期待 |
| --- | --- | --- | --- | --- |
| OP-01.literal-parameter | u8 | bool | n+1 | MemoryVm: [1] |
| OP-01.literal-parenthesized | u8 | bool | n+(1) | MemoryVm: [1] |
| OP-01.literal-expression-context | u8 | bool | n+(1+2) | MemoryVm: [1] |
| OP-01.nil-parameter-context | *u8 | bool | n+nil | MemoryVm: [1] |
| OP-01.literal-overflow | u8 | bool | n+256 | Core: literalのu8範囲error |
| OP-01.literal-negative | u8 | bool | n+(-1) | Core: literalのu8範囲error |
| OP-01.literal-result-context | u8 | N | n+1 | Core: custom結果boolと要求Nの不一致 |
| OP-01.explicit-operand-builtin | u8 | N | n+(1 as N) | MemoryVm: [3]。型確定operandに適合するbuiltinを選択 |
| OP-01.literal-kind-reject | bool | bool | n+1 | Core: bool文脈への整数literal不成立 |
| OP-01.literal-kind-accept | bool | bool | n+true | MemoryVm: [1] |

## 二項の右operand型によるoverload
<!-- ond-spec-id: conformance/operator-contracts/right-operand-overloads -->

`OP-01.rhs-overloads`は次の`main.ond`を共通manifestでcompileし、MemoryVmの`main.observe([])`の返値列を`[10, 20, 21]`と照合する。要件は`OP-01`であり、[operator](../../language/v1/expressions.md#user-defined-operator)と[代入](../../language/v1/statements.md#静的成立条件)に従う。

```ond
package main
type N u32
type B u32
operator (self:N) +(_:u8)->N{return (10 as N)}
operator (self:*N) +(_:B)->N{return (20 as N)}
func observe()->(N,N,N){n:=2 as N;a:=n+(3 as u8);n+=(3 as B);return a,n,n+(1 as N)}
func main(){_=observe}
```

次のtemplateのOTHERとEXPRを各行で置換し、独立projectで比較する。要件は`OP-01`であり、[operator](../../language/v1/expressions.md#user-defined-operator)に従う。

```ond
package main
type N u32
type B u32
type C struct{}
operator (self:N) +(_:u8)->N{return 10 as N}
operator (self:N) +(_:OTHER)->bool{return true}
func observe()->N{n:=2 as N;return n+(EXPR)}
func main(){_=observe}
```

| Case ID | OTHER | EXPR | 操作・期待 |
| --- | --- | --- | --- |
| OP-01.rhs-overload-literal-kind | C | 1+2 | MemoryVm: main.observe([]) -> [10] |
| OP-01.rhs-overload-literal-ambiguous | B | 1+2 | Core: 右operandに対する候補が曖昧なためcompile error |
| OP-01.rhs-overload-range-ambiguous | B | 256 | Core: 右operandに対する候補が曖昧なためcompile error |