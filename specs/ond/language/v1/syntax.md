# 構文一覧
<!-- ond-spec-id: language/v1-syntax-index -->

本書はOnd Language v1の宣言、式、文、型のEBNFを定義する。各productionは一度だけ定義する。

## 宣言
<!-- ond-spec-id: language/v1-declarations-grammar -->

```ebnf
TopLevelDecl  = ConstDecl | VarDecl | TypeDecl | FuncDecl | OperatorDecl .
OperatorDecl  = "operator" Receiver ( "+" | "-" | "*" | "/" | "%" | "[" "]" [ "=" ] | "len" ) Signature Block .
ConstDecl     = "const" ConstSpec | "const" "(" { ConstSpec ";" } ")" .
ConstSpec     = IdentifierList [ ":" Type ] "=" ExpressionList .
VarDecl       = "var" VarSpec | "var" "(" { VarSpec ";" } ")" .
VarSpec       = IdentifierList ":" Type [ "=" ExpressionList ]
              | IdentifierList "=" ExpressionList .
TypeDecl      = "type" TypeSpec | "type" "(" { TypeSpec ";" } ")" .
TypeSpec      = identifier [ TypeParameters ] Type .
FuncDecl      = "func" [ Receiver ] identifier [ TypeParameters ] Signature Block .
Receiver      = "(" identifier ":" ReceiverType ")" .
ReceiverType  = [ "*" ] ( AppliedType | NamedType ) .
TypeParameters= "[" identifier { "," identifier } "]" .
Signature     = "(" [ ParameterList ] ")" [ Result ] .
Result        = "->" Type | "->" "(" TypeList [ "," ] ")" .
ParameterList = ParameterDecl { "," ParameterDecl } [ "," ] .
ParameterDecl = identifier ":" Type .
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
PrimaryExpr   = Operand { Selector | Index | TypeApplication | Arguments | Conversion } .
TypeApplication = TypeArguments .
Selector      = "." identifier .
Index         = "[" Expression "]" .
Arguments     = "(" [ ExpressionList [ "," ] ] ")" .
Conversion    = "as" Type .
Operand       = Literal | NewExpr | LayoutExpr | identifier | QualifiedIdent | "(" Expression ")" .
NewExpr       = "new" "(" Type ")" .
LayoutExpr    = ( "sizeof" | "alignof" ) "(" Type ")" .
Literal       = BasicLit | CompositeLit .
BasicLit      = int_lit | float_lit | string_lit | "true" | "false" | "nil" .
CompositeLit  = LiteralType "{" [ ElementList [ "," ] ] "}" .
LiteralType   = ArrayType | InferredArrayType | AppliedType | NamedType .
InferredArrayType = "[" "..." "]" Type .
ElementList   = Element { "," Element } .
Element       = [ Key ":" ] Expression .
Key           = Expression .
ExpressionList= Expression { "," Expression } .
ConstExpression = Expression .
CallExpr      = PrimaryExpr Arguments .
```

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
              | IfStmt
              | ForStmt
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
DeferStmt     = "defer" Block .
BreakStmt     = "break" .
ContinueStmt  = "continue" .
IfStmt        = "if" [ SimpleStmt ";" ] Expression Block [ "else" ( IfStmt | Block ) ] .
ForStmt       = "for" ( Block | ConditionBlock | ForClauseBlock ) .
ConditionBlock= Expression Block .
ForClauseBlock= [ SimpleStmt ] ";" [ Expression ] ";" [ SimpleStmt ] Block .
```

## 型
<!-- ond-spec-id: language/v1-types-grammar -->

```ebnf
TypeArguments = "[" Type { "," Type } "]" .
Type          = AppliedType | NamedType | PointerType | ArrayType | StructType | FuncType .
NamedType     = identifier | QualifiedIdent .
AppliedType   = NamedType TypeArguments .
PointerType   = [ "raw" ] "*" Type .
ArrayType     = "[" ConstExpression "]" Type .
StructType    = "struct" "{" { FieldDecl ";" } "}" .
FieldDecl     = identifier ":" Type .
FuncType      = "func" TypeSignature .
TypeSignature = "(" [ TypeParameterList ] ")" [ Result ] .
TypeParameterList = TypeParameter { "," TypeParameter } [ "," ] .
TypeParameter = [ identifier ":" ] Type .
TypeList      = Type { "," Type } .
```


## 演算子の優先順位
<!-- ond-spec-id: syntax/operator-precedence -->

高い方から低い方へ、expression の優先順位は次の通りとする。

| Level | Operators |
| --- | --- |
| 7 | primary postfix: selector, index, call, `as` |
| 6 | unary: `+`, `-`, `!`, `^`, `*`, `&` |
| 5 | `*`, `/`, `%`, `<<`, `>>`, `&`, `&^` |
| 4 | `+`, `-`, <code>&#124;</code>, `^` |
| 3 | `==`, `!=`, `<`, `<=`, `>`, `>=` |
| 2 | `&&` |
| 1 | <code>&#124;&#124;</code> |

- 同じ precedence level の binary operator は左結合とする
- `as` は postfix conversion で、`x + y as u32` は `x + (y as u32)` と解釈する
