# コレクション反復の適合case
<!-- ond-spec-id: conformance/cases/collection-iteration -->

適用要件は `FLOW-05` とする。対象版、source 復元、初期状態、比較方法は[共通case契約](./README.md#入力と期待結果の読み方)に従う。Kagura 実行には[共通実行契約](./kagura-integers.md)を適用し、INPUT の全 word を 0 とする。

| Case ID | 入力 | Phaseと期待 |
| --- | --- | --- |
| `FLOW-05.array-live` | <code>package main<br>func main() {<br>    a := [3]u32{1,2,3}<br>    var sum:u32<br>    for x, i in a {<br>        if i == 0 { a = [3]u32{7,20,22}; continue }<br>        sum += x<br>    }<br>    unsafe { *(536871168 as raw *u32) = sum }<br>}<br></code> | Kagura 正常終了。OUTPUT の先頭 word は `42` |
| `FLOW-05.map-selection` | <code>package main<br>func main() {<br>    m := make(map[u32]u32)<br>    m[1] = 20<br>    m[2] = 22<br>    var sum:u32<br>    for _, x in m {<br>        m = nil<br>        sum += x<br>    }<br>    _ = m<br>    unsafe { *(536871168 as raw *u32) = sum }<br>}<br></code> | Kagura 正常終了。OUTPUT の先頭 word は `42` |
| `FLOW-05.keyword` | <code>package main<br>func main() { var in:u32 }<br></code> | Core 拒否。変数宣言の識別子位置に予約語 `in` がある |
