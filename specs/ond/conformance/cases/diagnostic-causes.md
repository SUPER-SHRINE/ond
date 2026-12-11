# 診断の独立した原因
<!-- ond-spec-id: conformance/cases/diagnostic-causes -->

要件はDIAG-01とし、[診断と成功結果](../../language/v1/declarations.md#診断と成功結果)を適用する。共通のOnd v1、manifestとCore操作は[case契約](./README.md#入力と期待結果の読み方)に従う。各caseは独立projectであり、main.ond全文をUTF-8/LF/末尾LFありで作成する。比較対象はcompileの成否、原因位置と独立原因の収集とする。

## 独立したsource原因
<!-- ond-spec-id: conformance/diagnostic-causes/independent -->

Case IDはDIAG-01.independent-causesとする。

```ond
package main
func a(){var x:i32=true}
func b(){var y=missing}
func main(){}
```

Coreで失敗し、aの型不一致とbの未定義名の両方を原因として報告する。各主位置は当該不成立sourceに対応するUTF-8 byte範囲である。
