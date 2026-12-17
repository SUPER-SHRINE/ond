# delete

`delete(m, key)`は、マップ`m`から`key`に一致する要素を削除します。\
`delete`は値を返さず、単独の文として使います。

## マップから要素を削除する

```ond title="main.ond"
package main

func main() {
    scores := make(map[u32]u32)
    scores[1] = 42
    delete(scores, 1)
    delete(scores, 2)

    var empty: map[u32]u32
    delete(empty, 1)
    _ = scores
    _ = empty
}
```

一致する要素がない場合や`m`が`nil`の場合、マップは変更されません。\
マップ型と登録・参照の例は[マップ](../types/maps.md)、作成は[make](make.md)を参照してください。\
削除の条件は[組み込み仕様](../../../../specs/ond/language/v1/builtins.md#map操作)で定義されています。
