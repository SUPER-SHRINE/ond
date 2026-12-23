# 構文一覧
<!-- ond-spec-id: language/v1-syntax-index -->

本書はOnd Language v1の宣言、式、文、型のEBNFを定義する。各productionは一度だけ定義する。

## 宣言
<!-- ond-spec-id: language/v1-declarations-grammar -->

```ebnf
TopLevelDecl  = ConstDecl | VarDecl | TypeDecl | FuncDecl | OperatorDecl .
OperatorDecl  = "operator" Receiver ( "+" | "-" | "*" | "/" | "%" ) FixedSignature Block .
ConstDecl     = "const" ConstSpec | "const" "(" { ConstSpec ";" } ")" .
ConstSpec     = IdentifierList [ ":" Type ] "=" ExpressionList .
VarDecl       = "var" VarSpec | "var" "(" { VarSpec ";" } ")" .
VarSpec       = IdentifierList ":" Type [ "=" ExpressionList ]
              | IdentifierList "=" ExpressionList .
TypeDecl      = "type" TypeSpec | "type" "(" { TypeSpec ";" } ")" .
TypeSpec      = identifier Type .
FuncDecl      = "func" [ Receiver ] identifier Signature Block .
Receiver      = "(" identifier ":" ReceiverType ")" .
ReceiverType  = [ "*" ] NamedType .
Signature     = "(" [ ParameterList ] ")" [ Result ] .
FixedSignature= "(" [ FixedParameterList [ "," ] ] ")" [ Result ] .
Result        = "->" Type | "->" "(" ResultSlot { "," ResultSlot } [ "," ] ")" .
ResultSlot    = [ identifier ":" ] Type .
ParameterList = ( FixedParameterList [ "," VariadicParameterDecl ] | VariadicParameterDecl ) [ "," ] .
FixedParameterList = ParameterDecl { "," ParameterDecl } .
ParameterDecl = identifier ":" Type .
VariadicParameterDecl = identifier ":" "..." Type .
IdentifierList= identifier { "," identifier } .
```

## 式
<!-- ond-spec-id: language/v1-expressions-grammar -->

```ebnf
Expression    = OrExpr .
OrExpr        = AndExpr { "||" AndExpr } .
AndExpr       = CompareExpr { "&&" CompareExpr } .
CompareExpr   = AddExpr { CompareOp AddExpr } .
CompareOp     = "==" | "!=" | "<" | "<=" | ">" | ">=" .
AddExpr       = MulExpr { AddOp MulExpr } .
AddOp         = "+" | "-" | "|" | "^" .
MulExpr       = UnaryExpr { MulOp UnaryExpr } .
MulOp         = "*" | "/" | "%" | "<<" | ">>" | "&" | "&^" .
UnaryExpr     = PrimaryExpr | UnaryOp UnaryExpr .
UnaryOp       = "+" | "-" | "!" | "^" | "*" | "&" .
PrimaryExpr   = Operand { Selector | Index | Slice | Arguments | Conversion } .
Selector      = "." identifier .
Index         = "[" Expression "]" .
Slice         = "[" Expression ":" Expression "]" .
Arguments     = "(" [ ArgumentList ] ")" .
ArgumentList  = Argument { "," Argument } [ "," ] .
Argument      = Expression | Spread .
Spread        = Expression "..." .
Conversion    = "as" Type | "as" "bits" NamedType .
Operand       = Literal | FuncLit | MakeExpr | identifier | QualifiedIdent | "(" Expression ")" .
MakeExpr      = "make" "(" Type { "," Expression } [ "," ] ")" .
FuncLit       = "func" Signature Block .
Literal       = BasicLit | CompositeLit .
BasicLit      = int_lit | float_lit | string_lit | "true" | "false" | "nil" .
CompositeLit  = LiteralType "{" [ ElementList [ "," ] ] "}" .
LiteralType   = ArrayType | InferredArrayType | SliceType | MapType | NamedType .
InferredArrayType = "[" "..." "]" Type .
ElementList   = Element { "," Element } .
Element       = [ Key ":" ] Expression .
Key           = Expression .
ExpressionList= Expression { "," Expression } .
ConstExpression = Expression .
CallExpr      = PrimaryExpr Arguments .
```

operand位置で`map`から始まる`MapType`の直後に`{`がある場合は、`CompositeLit`として構文解析する。\
制御構文のheaderで`MapType`または`NamedType`に続く`{`を文の本体と区別するには、最初の要素が`Key ":"`から始まるか、空の`{}`の直後に式の続きや本体の`{`があることを要求する。\
この区別は、headerで括弧や引数リストなどに囲まれた部分式には適用しない。\
その他の`map`は[型の条件](./static-checking.md#型)に従って扱う。

`as`のあとに識別子`bits`と`NamedType`が続く場合は、`as bits`の構文として解析する。\
それ以外の位置では`bits`を通常の識別子とする。

## 文
<!-- ond-spec-id: language/v1-statements-grammar -->

```ebnf
Block         = "{" { Statement ";" } "}" .
Statement     = DeclStmt
              | SimpleStmt
              | ReturnStmt
              | TrapStmt
              | AsmStmt
              | DeferStmt
              | BreakStmt
              | ContinueStmt
              | FallthroughStmt
              | IfStmt
              | ForStmt
              | SwitchStmt
              | RoleStmt
              | UnsafeStmt
              | Block .
DeclStmt      = ConstDecl | VarDecl .
SimpleStmt    = EmptyStmt | ExpressionStmt | Assignment | IncDecStmt | ShortVarDecl .
EmptyStmt     = .
ExpressionStmt= CallExpr .
Assignment    = ExpressionList "=" ExpressionList
              | Expression AssignOp Expression .
AssignOp      = "+=" | "-=" | "*=" | "/=" | "%="
              | "&=" | "|=" | "^=" | "&^=" | "<<=" | ">>=" .
IncDecStmt    = Expression ( "++" | "--" ) .
ShortVarDecl  = IdentifierList ":=" ExpressionList .
ReturnStmt    = "return" [ ExpressionList ] .
TrapStmt      = "trap" string_lit .
AsmStmt       = InlineAssembly .
UnsafeStmt    = "unsafe" Block .
DeferStmt     = "defer" CallExpr .
BreakStmt     = "break" .
ContinueStmt  = "continue" .
FallthroughStmt = "fallthrough" .
IfStmt        = "if" [ SimpleStmt ";" ] Expression Block [ "else" ( IfStmt | Block ) ] .
ForStmt       = "for" ( Block | ConditionBlock | ForClauseBlock | IterationBlock ) .
IterationBlock= Identifier [ "," Identifier ] "in" Expression Block .
ConditionBlock= Expression Block .
ForClauseBlock= [ SimpleStmt ] ";" [ Expression ] ";" [ SimpleStmt ] Block .
SwitchStmt    = "switch" Expression "{" { ";" } { SwitchClause } "}" .
SwitchClause  = ( "case" ExpressionList | "default" ) ":" { Statement ";" } .
```

## 型
<!-- ond-spec-id: language/v1-types-grammar -->

```ebnf
Type          = NamedType | PointerType | ArrayType | SliceType | MapType | StructType | InterfaceType | FuncType .
MapType       = "map" "[" Type "]" Type .
SliceType     = "[" "]" Type .
NamedType     = identifier | QualifiedIdent .
PointerType   = [ "raw" ] "*" Type .
ArrayType     = "[" ConstExpression "]" Type .
StructType    = "struct" "{" { FieldDecl ";" } "}" .
FieldDecl     = identifier ":" Type | NamedType .
InterfaceType = "interface" "{" { InterfaceMember ";" } "}" .
InterfaceMember = identifier TypeSignature | NamedType .
FuncType      = "func" TypeSignature .
TypeSignature = "(" [ FuncTypeParameterList ] ")" [ Result ] .
FuncTypeParameterList = ( FixedFuncTypeParameterList [ "," VariadicFuncTypeParameter ] | VariadicFuncTypeParameter ) [ "," ] .
FixedFuncTypeParameterList = FuncTypeParameter { "," FuncTypeParameter } .
FuncTypeParameter = [ identifier ":" ] Type .
VariadicFuncTypeParameter = [ identifier ":" ] "..." Type .
```


## 演算子の優先順位
<!-- ond-spec-id: syntax/operator-precedence -->

高い方から低い方へ、expression の優先順位は次の通りとする。

| Level | Operators |
| --- | --- |
| 7 | primary postfix: selector, index, slice, call, `as`, `as bits` |
| 6 | unary: `+`, `-`, `!`, `^`, `*`, `&` |
| 5 | `*`, `/`, `%`, `<<`, `>>`, `&`, `&^` |
| 4 | `+`, `-`, <code>&#124;</code>, `^` |
| 3 | `==`, `!=`, `<`, `<=`, `>`, `>=` |
| 2 | `&&` |
| 1 | <code>&#124;&#124;</code> |

- 同じ precedence level の binary operator は左結合とする
- `as` は postfix conversion で、`x + y as u32` は `x + (y as u32)` と解釈する
- `as bits` も postfix conversion で、`x & y as bits u32` は `x & (y as bits u32)` と解釈する
