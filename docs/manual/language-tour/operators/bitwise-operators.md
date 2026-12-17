# bit演算子

二項の `&`、`|`、`^`、`&^` は同じ整数型の operand を受け取り、その型の値を返します。\
単項の `^` は一つの整数operandを反転します。\
シフトは左辺の整数型を結果型にし、 `u32` のcountを取ります。

bitごとの演算とシフト結果は[整数演算仕様](../../../../specs/ond/language/v1/runtime-behavior.md#integer-arithmetic)に定められています。

## bitwise AND `&`

```ond title="main.ond"
package main
func main() {
    var selected: u8 = 0b1101 & 0b0101 // 0b0101
    _ = selected
}
```

## bitwise OR `|`

```ond title="main.ond"
package main
func main() {
    var combined: u8 = 0b1001 | 0b0110 // 0b1111
    _ = combined
}
```

## bitwise XOR `^`

```ond title="main.ond"
package main
func main() {
    var difference: u8 = 0b1100 ^ 0b1010 // 0b0110
    _ = difference
}
```

## bitwise NOT `^`

```ond title="main.ond"
package main
func main() {
    var inverted: u8 = ^0b00001111 // 0b11110000
    _ = inverted
}
```

## AND-NOT `&^`

```ond title="main.ond"
package main
func main() {
    var remaining: u8 = 0b1111 &^ 0b0101 // 0b1010
    _ = remaining
}
```

## 左シフト `<<`

`3` (`00000011`) を2 bit左へ移動すると `00001100` になり、結果は12です。

```ond title="main.ond"
package main
func main() {
    var shifted: u8 = 3 << 2 // 12
    _ = shifted
}
```

## 右シフト `>>`

`12` (`00001100`) を2 bit右へ移動すると `00000011` になり、結果は3です。

左辺と結果の型は同じ整数型です。\
unsigned 型では上位 bit に 0 が入り、signed 型では元の最上位 bit で埋められます。

```ond title="main.ond"
package main
func main() {
    var shifted: u8 = 12 >> 2 // 3
    _ = shifted
}
```
