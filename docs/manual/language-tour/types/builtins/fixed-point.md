# 固定小数点数

`q16`は小数部に16ビット、`q32`は小数部に32ビットを使う固定小数点型です。

| 型 | 格納幅 | 最小値 | 最大値 | 刻み幅 |
| --- | ---: | ---: | ---: | ---: |
| `q16` | 32ビット | −32,768 | 32,768 − 2⁻¹⁶ | 2⁻¹⁶ |
| `q32` | 64ビット | −2,147,483,648 | 2,147,483,648 − 2⁻³² | 2⁻³² |

たとえば`q16`の最大値は、32,768より1刻み（2⁻¹⁶）小さい値です。

## 固定小数点型を使う

たとえば`1.5`と`-0.25`をそれぞれの型で受け取れます。

```ond title="main.ond"
package main

func main() {
    var shortFraction: q16 = 1.5
    var longFraction:  q32 = -0.25

    _ = shortFraction
    _ = longFraction
}
```

小数リテラルの書式は[字句仕様](../../../../../specs/ond/language/v1/lexical.md#source形式)、固定小数点型の範囲は[型仕様](../../../../../specs/ond/language/v1/types.md#型)、演算時の丸めは[固定小数点演算](../../../../../specs/ond/language/v1/runtime-behavior.md#fixed-point-arithmetic)で定義されています。

格納ビットを扱う例は[型変換](../conversions.md#固定小数点の格納ビットを再解釈する)と[bit演算子](../../operators/bitwise-operators.md#固定小数点の小数部を取り出す)を参照してください。
