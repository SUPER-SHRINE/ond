# 浮動小数点数

`1.5`や`1e-2`のような小数リテラルは、型文脈がなければ`f32`になります。\
倍精度で扱うときは`f64`を指定します。

| 型 | 有限値の最小値 | 有限値の最大値 | 最小の正の値 |
| --- | ---: | ---: | ---: |
| `f32` | −3.40282 × 10³⁸ | 3.40282 × 10³⁸ | 1.40130 × 10⁻⁴⁵ |
| `f64` | −1.79769 × 10³⁰⁸ | 1.79769 × 10³⁰⁸ | 4.94066 × 10⁻³²⁴ |

表の数値は有効数字6桁の概数で、どちらの型でも最小の正の値は非正規化数です。\
正負の無限大と`NaN`も表現できます。

## 小数と指数で表す

指数表記の`1e-2`は、10進数の`0.01`を表します。

```ond title="main.ond"
package main

func main() {
    var ratio:   f32 = 1.5
    var small:   f32 = 1e-2
    var precise: f64 = 1.5

    _ = ratio + small
    _ = precise
}
```

`precise`には倍精度の`f64`値が入り、`ratio + small`は`f32`の結果になります。\
リテラルの書式は[字句仕様](../../../../../specs/ond/language/v1/lexical.md#source形式)、型の決まり方は[型仕様](../../../../../specs/ond/language/v1/types.md#型同一性)、丸めは[浮動小数点演算](../../../../../specs/ond/language/v1/runtime-behavior.md#floating-point-arithmetic)を参照してください。
