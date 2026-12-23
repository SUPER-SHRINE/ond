use crate::source::{FileId, Span};

pub mod ast {
    use super::{FileId, Span};
    use std::collections::BTreeMap;

    #[derive(Debug, Clone)]
    pub struct Project {
        pub packages: Vec<Package>,
    }

    #[derive(Debug, Clone)]
    pub struct Package {
        pub logical_path: String,
        pub files: Vec<File>,
    }

    #[derive(Debug, Clone)]
    pub struct File {
        pub file_id: FileId,
        pub span: Span,
        pub package: PackageClause,
        pub imports: Vec<ImportDecl>,
        pub decls: Vec<TopLevelDecl>,
    }

    #[derive(Debug, Clone)]
    pub struct PackageClause {
        pub name: String,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct ImportDecl {
        pub alias: Option<Ident>,
        pub path: String,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum TopLevelDecl {
        Const(ConstDecl),
        Var(VarDecl),
        Type(TypeDecl),
        Func(FuncDecl),
        Operator(OperatorDecl),
    }

    #[derive(Debug, Clone)]
    pub struct ConstDecl {
        pub specs: Vec<ConstSpec>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct ConstSpec {
        pub names: Vec<Ident>,
        pub ty: Option<Type>,
        pub values: Vec<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct VarDecl {
        pub specs: Vec<VarSpec>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct VarSpec {
        pub names: Vec<Ident>,
        pub ty: Option<Type>,
        pub values: Vec<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct TypeDecl {
        pub specs: Vec<TypeSpec>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct TypeSpec {
        pub name: Ident,
        pub ty: Type,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct FuncDecl {
        pub receiver: Option<Box<Field>>,
        pub name: Ident,
        pub signature: Signature,
        pub body: Block,
        pub span: Span,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum OperatorName {
        Add,
        Sub,
        Mul,
        Div,
        Rem,
    }

    #[derive(Debug, Clone)]
    pub struct OperatorDecl {
        pub name: OperatorName,
        pub signature: Signature,
        pub body: Block,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct Signature {
        pub params: Vec<Field>,
        pub variadic: bool,
        pub results: Vec<Type>,
        /// Names keyed by their position in `results`.
        pub result_names: BTreeMap<usize, Ident>,
        pub span: Span,
    }

    /// Function types carry optional documentation names, not local bindings.
    #[derive(Debug, Clone)]
    pub struct TypeSignature {
        pub params: Vec<TypeParameter>,
        pub variadic: bool,
        pub results: Vec<Type>,
        /// Documentation names keyed by their position in `results`.
        pub result_names: BTreeMap<usize, Ident>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct TypeParameter {
        pub name: Option<Ident>,
        pub ty: Type,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct Field {
        pub name: Ident,
        pub ty: Type,
        pub embedded: bool,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct Block {
        pub statements: Vec<Stmt>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum Stmt {
        Const(ConstDecl),
        Var(VarDecl),
        ShortVar(ShortVarDecl),
        Assign(AssignStmt),
        Expr(ExprStmt),
        Return(ReturnStmt),
        Defer(DeferStmt),
        InlineAssembly(InlineAssembly),
        Unsafe(Block),
        Trap { message: String, span: Span },
        Break(Span),
        Continue(Span),
        Block(Block),
        If(IfStmt),
        For(ForStmt),
        Switch(SwitchStmt),
        Fallthrough(Span),
    }

    #[derive(Debug, Clone)]
    pub struct SwitchStmt {
        pub subject: Expr,
        pub clauses: Vec<SwitchClause>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct SwitchClause {
        /// An empty label list denotes `default`.
        pub labels: Vec<Expr>,
        pub body: Block,
    }

    #[derive(Debug, Clone)]
    pub struct AsmBinding {
        pub register: crate::inline_asm::Register,
        pub direction: crate::inline_asm::Direction,
        pub value: Expr,
    }
    #[derive(Debug, Clone)]
    pub struct InlineAssembly {
        pub noreturn: bool,
        pub bindings: Vec<AsmBinding>,
        pub program: crate::inline_asm::Program,
        pub span: Span,
    }
    #[derive(Debug, Clone)]
    pub struct ShortVarDecl {
        pub names: Vec<Ident>,
        pub values: Vec<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct AssignStmt {
        pub targets: Vec<Expr>,
        pub values: Vec<Expr>,
        pub op: Option<BinaryOp>,
        pub implicit_one: bool,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct ExprStmt {
        pub expr: Expr,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct ReturnStmt {
        pub values: Vec<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct DeferStmt {
        pub call: Expr,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct IfStmt {
        pub init: Option<Box<Stmt>>,
        pub condition: Expr,
        pub then_block: Block,
        pub else_branch: Option<Box<Stmt>>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum ForKind {
        Iteration {
            bindings: Vec<Ident>,
            source: Expr,
        },
        Infinite,
        While(Expr),
        ThreeClause {
            init: Option<Box<Stmt>>,
            condition: Option<Expr>,
            post: Option<Box<Stmt>>,
        },
    }

    #[derive(Debug, Clone)]
    pub struct ForStmt {
        pub kind: ForKind,
        pub body: Block,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct Ident {
        pub name: String,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum Type {
        Named(Path),
        Pointer(Box<Type>, Span),
        RawPointer(Box<Type>, Span),
        Array {
            /// None denotes `[...]T`, valid only as a composite literal type.
            len: Option<Box<Expr>>,
            element: Box<Type>,
            span: Span,
        },
        Slice(Box<Type>, Span),
        Map {
            key: Box<Type>,
            value: Box<Type>,
            span: Span,
        },
        Struct {
            fields: Vec<Field>,
            span: Span,
        },
        Interface {
            members: Vec<InterfaceMember>,
            span: Span,
        },
        Func {
            signature: TypeSignature,
            span: Span,
        },
    }

    #[derive(Debug, Clone)]
    pub enum InterfaceMember {
        Embedded(Path),
        Method(Ident, TypeSignature),
    }

    #[derive(Debug, Clone)]
    pub struct Path {
        pub segments: Vec<Ident>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum Literal {
        Int(String, Span),
        Float(String, Span),
        String(String, Span),
        Bool(bool, Span),
        Nil(Span),
    }

    #[derive(Debug, Clone)]
    pub struct CompositeElement {
        pub key: Option<Expr>,
        pub value: Expr,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum Expr {
        Literal(Literal),
        Name(Path),
        Lambda {
            signature: Signature,
            body: Box<Block>,
            span: Span,
        },
        Unary {
            op: UnaryOp,
            expr: Box<Expr>,
            span: Span,
        },
        Binary {
            op: BinaryOp,
            lhs: Box<Expr>,
            rhs: Box<Expr>,
            span: Span,
        },
        Call {
            callee: Box<Expr>,
            args: Vec<Expr>,
            span: Span,
        },
        MakeSlice {
            ty: Type,
            args: Vec<Expr>,
            span: Span,
        },
        Spread(Box<Expr>, Span),
        SliceRange {
            base: Box<Expr>,
            lo: Box<Expr>,
            hi: Box<Expr>,
            span: Span,
        },
        Selector {
            base: Box<Expr>,
            field: Ident,
            span: Span,
        },
        Index {
            base: Box<Expr>,
            index: Box<Expr>,
            span: Span,
        },
        Cast {
            expr: Box<Expr>,
            ty: Type,
            span: Span,
        },
        BitCast {
            expr: Box<Expr>,
            ty: Type,
            span: Span,
        },
        Composite {
            ty: Type,
            elements: Vec<CompositeElement>,
            span: Span,
        },
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum UnaryOp {
        Plus,
        Minus,
        Not,
        BitNot,
        Deref,
        AddrOf,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BinaryOp {
        Add,
        Sub,
        Mul,
        Div,
        Rem,
        BitAnd,
        BitOr,
        BitXor,
        BitAndNot,
        ShiftLeft,
        ShiftRight,
        Eq,
        Ne,
        Lt,
        Le,
        Gt,
        Ge,
        AndAnd,
        OrOr,
    }

    impl Literal {
        pub fn span(&self) -> Span {
            match self {
                Self::Int(_, span)
                | Self::Float(_, span)
                | Self::String(_, span)
                | Self::Bool(_, span)
                | Self::Nil(span) => *span,
            }
        }
    }

    impl Expr {
        pub fn span(&self) -> Span {
            match self {
                Self::Literal(literal) => literal.span(),
                Self::Name(path) => path.span,
                Self::Unary { span, .. }
                | Self::Lambda { span, .. }
                | Self::Binary { span, .. }
                | Self::Call { span, .. }
                | Self::MakeSlice { span, .. }
                | Self::Spread(_, span)
                | Self::SliceRange { span, .. }
                | Self::Selector { span, .. }
                | Self::Index { span, .. }
                | Self::Cast { span, .. }
                | Self::BitCast { span, .. }
                | Self::Composite { span, .. } => *span,
            }
        }
    }
}

pub mod hir {
    use std::collections::BTreeMap;

    use super::ast;
    use crate::project::PackageId;
    use crate::semantic::{FunctionType, TypeId, TypeTable};
    use crate::source::{FileId, Span};

    #[derive(Debug, Clone)]
    pub struct Project {
        pub types: TypeTable,
        pub symbols: Vec<Symbol>,
        pub packages: Vec<Package>,
        pub entry_package: PackageId,
        pub initialization_order: Vec<PackageId>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct SymbolId(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SymbolKind {
        Constant,
        Global,
        Function,
        Type,
    }

    #[derive(Debug, Clone)]
    pub struct Symbol {
        pub id: SymbolId,
        pub package: PackageId,
        pub name: String,
        pub canonical_name: String,
        pub kind: SymbolKind,
        pub exported: bool,
        pub span: Span,
    }

    impl Project {
        /// Resolve a package-level name after lexical locals have been checked.
        pub fn resolve_symbol(
            &self,
            from: PackageId,
            file: FileId,
            qualifier: Option<&str>,
            name: &str,
        ) -> Result<&Symbol, String> {
            let owner = if let Some(qualifier) = qualifier {
                let current = self
                    .packages
                    .iter()
                    .find(|package| package.id == from)
                    .ok_or("unknown source package")?;
                current
                    .import_names
                    .get(&file)
                    .and_then(|imports| imports.get(qualifier))
                    .copied()
                    .ok_or_else(|| format!("unknown imported package `{qualifier}`"))?
            } else {
                from
            };
            let symbol = self
                .symbols
                .iter()
                .find(|symbol| symbol.package == owner && symbol.name == name)
                .ok_or_else(|| format!("unknown identifier `{name}`"))?;
            if qualifier.is_some() && !symbol.exported {
                return Err(format!("`{name}` is not exported"));
            }
            Ok(symbol)
        }
    }

    #[derive(Debug, Clone)]
    pub struct Package {
        pub id: PackageId,
        pub name: String,
        pub logical_path: String,
        pub imports: Vec<PackageId>,
        pub import_names: BTreeMap<FileId, BTreeMap<String, PackageId>>,
        pub files: Vec<File>,
        pub items: Vec<Item>,
        pub statics: Vec<Static>,
        pub generated_functions: Vec<FuncItem>,
        pub initializer: Option<FuncItem>,
    }

    #[derive(Debug, Clone)]
    pub struct Static {
        pub symbol: String,
        pub value: Expr,
        pub exported: bool,
        /// The logical value excludes the trailing zero stored in read-only data.
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct File {
        pub file_id: crate::source::FileId,
        pub package_name: String,
    }

    #[derive(Debug, Clone)]
    pub enum Item {
        Const(ConstItem),
        Var(VarItem),
        Type(TypeItem),
        Func(FuncItem),
    }

    #[derive(Debug, Clone)]
    pub struct ConstItem {
        pub names: Vec<String>,
        pub values: Vec<Expr>,
        pub span: crate::source::Span,
    }

    #[derive(Debug, Clone)]
    pub struct VarItem {
        pub names: Vec<String>,
        /// One slot per declared value; None discards it without storage.
        pub globals: Vec<Option<Global>>,
        pub initializer: Option<ValueList>,
        pub span: crate::source::Span,
    }

    #[derive(Debug, Clone)]
    pub struct Global {
        pub symbol: String,
        pub ty: TypeId,
        pub initializer: Option<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct TypeItem {
        pub name: String,
        pub ty: TypeId,
        pub span: crate::source::Span,
    }

    #[derive(Debug, Clone)]
    pub struct Parameter {
        pub name: String,
        pub ty: TypeId,
        pub span: crate::source::Span,
    }

    #[derive(Debug, Clone)]
    pub struct Signature {
        pub parameters: Vec<Parameter>,
        pub variadic: bool,
        pub returns: Vec<TypeId>,
        pub span: crate::source::Span,
    }

    impl Signature {
        pub fn function_type(&self) -> FunctionType {
            FunctionType {
                variadic: self.variadic,
                parameters: self
                    .parameters
                    .iter()
                    .map(|parameter| parameter.ty)
                    .collect(),
                returns: self.returns.clone(),
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct FuncItem {
        pub name: String,
        /// Exact receiver type for methods, including pointer-ness.
        pub receiver: Option<TypeId>,
        pub signature: Signature,
        pub body: Body,
        pub span: crate::source::Span,
        pub canonical_name: String,
    }

    #[derive(Debug, Clone)]
    pub enum Body {
        Typed(TypedBody),
    }

    #[derive(Debug, Clone)]
    pub struct TypedBody {
        pub locals: Vec<Local>,
        pub block: Block,
        pub epilogue: Option<Block>,
        /// Result positions that read local storage after the epilogue.
        pub named_results: BTreeMap<usize, LocalId>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct LocalId(pub u32);

    #[derive(Debug, Clone)]
    pub struct Local {
        pub id: LocalId,
        pub name: String,
        pub ty: TypeId,
        pub kind: LocalKind,
        pub span: Span,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LocalKind {
        Parameter,
        User,
    }

    #[derive(Debug, Clone)]
    pub struct Block {
        pub statements: Vec<Stmt>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub enum Stmt {
        LocalDecl {
            locals: Vec<Option<LocalId>>,
            values: ValueList,
            span: Span,
        },
        Assign {
            targets: Vec<Option<Expr>>,
            values: ValueList,
            op: Option<ast::BinaryOp>,
            overloaded: Option<Call>,
            span: Span,
        },
        BufferFree {
            handle: Expr,
            span: Span,
        },
        MapWrite {
            map: Expr,
            key: Expr,
            value: Option<Expr>,
            span: Span,
        },
        InlineAssembly {
            noreturn: bool,
            inputs: Vec<(crate::inline_asm::Register, Expr)>,
            outputs: Vec<(crate::inline_asm::Register, Expr)>,
            program: crate::inline_asm::Program,
            span: Span,
        },
        Expr(Expr),
        Call(Call),
        Return {
            values: ValueList,
            span: Span,
        },
        Trap {
            message: String,
            span: Span,
        },
        Block(Block),
        If {
            condition: Expr,
            then_block: Block,
            else_block: Block,
            span: Span,
        },
        For {
            condition: Option<Expr>,
            body: Block,
            post: Block,
            span: Span,
        },
        Switch {
            subject: Expr,
            clauses: Vec<SwitchClause>,
            span: Span,
        },
        Break(Span),
        Continue(Span),
    }

    #[derive(Debug, Clone)]
    pub struct SwitchClause {
        pub labels: Vec<Expr>,
        pub body: Block,
        pub fallthrough: Option<Span>,
    }

    #[derive(Debug, Clone)]
    pub struct Expr {
        pub kind: ExprKind,
        pub ty: TypeId,
        pub span: Span,
    }

    /// A multiple-result call is evaluated once, not once per destination.
    /// Multiple results are not a first-class tuple value.
    #[derive(Debug, Clone)]
    pub enum ValueList {
        Expressions(Vec<Expr>),
        Call(Call),
        MapLookup(Expr),
        MapNext {
            map: Expr,
            bucket: Expr,
            previous: Expr,
            key_type: TypeId,
            value_type: TypeId,
        },
    }

    impl ValueList {
        pub fn types(&self) -> Vec<TypeId> {
            match self {
                Self::Expressions(values) => values.iter().map(|value| value.ty).collect(),
                Self::Call(call) => call.signature.returns.clone(),
                Self::MapLookup(value) => vec![value.ty, TypeId::BOOL],
                Self::MapNext {
                    map,
                    key_type,
                    value_type,
                    ..
                } => {
                    vec![TypeId::U32, map.ty, *key_type, *value_type, TypeId::BOOL]
                }
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct Call {
        pub callee: Box<Expr>,
        pub signature: FunctionType,
        pub arguments: Vec<Expr>,
        pub span: Span,
    }

    #[derive(Debug, Clone)]
    pub struct InterfaceBinding {
        pub key: crate::semantic::MethodKey,
        pub path: Vec<(u32, TypeId)>,
        pub symbol: String,
        pub signature: FunctionType,
        pub function_type: TypeId,
    }

    #[derive(Debug, Clone)]
    pub enum ExprKind {
        Zero,
        Integer(u64),
        Float32(u32),
        Float64(u64),
        Fixed(u64),
        Bool(bool),
        Nil,
        Local(LocalId),
        Global(String),
        Dereference(Box<Expr>),
        AddressOf(Box<Expr>),
        Field {
            base: Box<Expr>,
            index: u32,
        },
        Index {
            base: Box<Expr>,
            index: Box<Expr>,
        },
        Composite(Vec<(u32, Expr)>),
        MapLiteral(Vec<(Expr, Expr)>),
        BufferAlloc(Box<Expr>),
        BufferLen(Box<Expr>),
        BufferRaw(Box<Expr>),
        MapMake(Option<Box<Expr>>),
        MapLookup {
            map: Box<Expr>,
            key: Box<Expr>,
        },
        MapLen(Box<Expr>),
        SliceMake {
            length: Box<Expr>,
            capacity: Option<Box<Expr>>,
        },
        SliceAppend {
            slice: Box<Expr>,
            values: Vec<Expr>,
            spread: bool,
        },
        SliceRange {
            base: Box<Expr>,
            lo: Box<Expr>,
            hi: Box<Expr>,
        },
        SliceMeasure {
            slice: Box<Expr>,
            capacity: bool,
        },
        Function(String),
        Closure {
            symbol: String,
            environment: Option<Box<Expr>>,
        },
        CaptureEnvironment(Box<Expr>),
        StringBytes(Vec<u8>),
        Here {
            path: Vec<u8>,
            line: u32,
        },
        StringConvert(Box<Expr>),
        InterfaceMethod {
            receiver: Box<Expr>,
            key: crate::semantic::MethodKey,
            receiver_type: TypeId,
        },
        InterfacePack {
            value: Box<Expr>,
            pointer_type: TypeId,
            methods: Vec<InterfaceBinding>,
        },
        InterfaceNarrow(Box<Expr>),
        EvaluatedLength {
            value: Box<Expr>,
            length: u32,
        },
        Call(Box<Call>),
        Unary {
            op: ast::UnaryOp,
            operand: Box<Expr>,
        },
        Binary {
            op: ast::BinaryOp,
            lhs: Box<Expr>,
            rhs: Box<Expr>,
        },
        Cast {
            value: Box<Expr>,
        },
        BitCast {
            value: Box<Expr>,
        },
    }
}

pub mod mir {
    pub use crate::mir::*;
}
