# bit演算子

二項の `&`、`|`、`^`、`&^` は同じ整数型の operand を受け取り、その型の値を返します。\
単項の `^` は一つの整数operandを反転します。\
シフトは左辺の整数型を結果型にし、 `u32` のcountを取ります。

bitごとの演算とシフト結果は[整数演算仕様](../../../specs/ond/language/v1/runtime-behavior.md#integer-arithmetic)に定められています。

## bitwise AND `&`

```ond title="main.ond"
package main
func main() {
    var flags:    u8 = 0b1101
    var mask:     u8 = 0b0101
    var selected: u8 = flags & mask // 0b0101
    _ = selected
}
```

## bitwise OR `|`

```ond title="main.ond"
package main
func main() {
    var left:     u8 = 0b1001
    var right:    u8 = 0b0110
    var combined: u8 = left | right // 0b1111
    _ = combined
}
```

## bitwise XOR `^`

```ond title="main.ond"
package main
func main() {
    var left:       u8 = 0b1100
    var right:      u8 = 0b1010
    var difference: u8 = left ^ right // 0b0110
    _ = difference
}
```

### 異なる bit を残す

結果の `difference` は 6 になります。

## bitwise NOT `^`

```ond title="main.ond"
package main
func main() {
    var bits:     u8 = 0b00001111
    var inverted: u8 = ^bits // 0b11110000
    _ = inverted
}
```

## AND-NOT `&^`

```ond title="main.ond"
package main
func main() {
    var flags:     u8 = 0b1111
    var clearMask: u8 = 0b0101
    var remaining: u8 = flags &^ clearMask // 0b1010
    _ = remaining
}
```

## 左シフト `<<`

```ond title="main.ond"
package main
func main() {
    var bits:    u8 = 3
    var shifted: u8 = bits << 2 // 12
    _ = shifted
}
```

### bit を左へ動かす

`3` (`00000011`) を2 bit左へ移動すると `00001100` になり、結果は12です。

## 右シフト `>>`

```ond title="main.ond"
package main
func main() {
    var bits:    u8 = 12
    var shifted: u8 = bits >> 2 // 3
    _ = shifted
}
```

### bit を右へ動かす

`12` (`00001100`) を2 bit右へ移動すると `00000011` になり、結果は3です。

### 型による上位 bit

左辺と結果の型は同じ整数型です。\
unsigned 型では上位 bit に 0 が入り、signed 型では元の最上位 bit で埋められます。
