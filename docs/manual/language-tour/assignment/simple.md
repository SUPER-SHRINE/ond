# 代入

`=`で左辺の場所へ値を格納します。

## 変数へ値を代入する

左辺は代入可能な場所、右辺はその型に適合する値にします。

```ond title="main.ond"
package main
func main() {
    var count: u32 = 2
    count = 5
    _ = count
}
```

### 複数戻り値

関数の戻り値が複数ある場合の代入については[複数の値を返す](../functions/returns.md#複数の値を返す)を参照してください。
