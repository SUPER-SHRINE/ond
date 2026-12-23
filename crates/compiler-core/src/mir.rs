mod display;
mod narrow_f32_roundtrip;
mod validate;
mod validate_flow;
mod validate_globals;
mod validate_guards;
mod validate_operations;
mod validate_types;

use crate::project::PackageId;
pub use crate::semantic::{FunctionType, MethodKey, TypeId, TypeKind, TypeTable};
use crate::source::Span;

pub use display::format_project;
pub(crate) use narrow_f32_roundtrip::elide_narrow_f32_roundtrips;
pub use validate::{ValidationError, validate_function, validate_project};

pub const INTERFACE_ADAPTER_PREFIX: &str = "\u{1}ond.interface.adapter.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub types: TypeTable,
    pub packages: Vec<Package>,
    /// Reserved for format compatibility. Ond source projects must leave this empty.
    pub initialization_order: Vec<PackageId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub id: PackageId,
    pub imports: Vec<PackageId>,
    pub logical_path: String,
    pub functions: Vec<Function>,
    pub globals: Vec<Global>,
    pub statics: Vec<Static>,
    pub initializer: Option<Function>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Global {
    pub symbol: String,
    pub ty: TypeId,
    pub initializer: Option<StaticValue>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Static {
    pub symbol: String,
    pub value: StaticValue,
    pub exported: bool,
    /// The logical value excludes the trailing zero stored in read-only data.
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticValue {
    pub ty: TypeId,
    pub kind: StaticValueKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticValueKind {
    Zero,
    Integer(u64),
    Float32(u32),
    NumericBits(u64),
    Bool(bool),
    Nil,
    StringBytes(Vec<u8>),
    Function {
        symbol: String,
        signature: FunctionType,
    },
    Composite(Vec<(u32, StaticValue)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub parameters: Vec<LocalId>,
    pub returns: Vec<TypeId>,
    pub locals: Vec<Local>,
    pub values: Vec<Value>,
    pub blocks: Vec<BasicBlock>,
    pub entry: BlockId,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub id: LocalId,
    pub name: Option<String>,
    pub ty: TypeId,
    pub kind: LocalKind,
    pub address_taken: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Parameter,
    User,
    Temporary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    pub id: ValueId,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    pub id: BlockId,
    pub parameters: Vec<ValueId>,
    pub instructions: Vec<Instruction>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub id: InstructionId,
    pub results: Vec<ValueId>,
    pub kind: InstructionKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstructionKind {
    InlineAssembly {
        program: crate::inline_asm::Program,
        noreturn: bool,
        inputs: Vec<(crate::inline_asm::Register, ValueId)>,
        outputs: Vec<(crate::inline_asm::Register, TypeId)>,
    },
    Constant(Constant),
    PackClosure {
        symbol: String,
        environment: ValueId,
    },
    CaptureEnvironment {
        base: ValueId,
    },
    Unary {
        op: UnaryOp,
        operand: ValueId,
    },
    Binary {
        op: BinaryOp,
        lhs: ValueId,
        rhs: ValueId,
        overflow: OverflowBehavior,
    },
    Cast {
        value: ValueId,
        to: TypeId,
        behavior: CastBehavior,
    },
    BufferAlloc {
        size: ValueId,
    },
    BufferFree {
        handle: ValueId,
    },
    BufferLen {
        handle: ValueId,
    },
    BufferRaw {
        handle: ValueId,
    },
    MapMake {
        hint: Option<ValueId>,
    },
    MapLookup {
        map: ValueId,
        key: ValueId,
    },
    MapLen {
        map: ValueId,
    },
    // The previous entry is a managed heap base in a map-typed internal slot.
    MapNext {
        map: ValueId,
        bucket: ValueId,
        previous: ValueId,
    },
    MapWrite {
        map: ValueId,
        key: ValueId,
        value: Option<ValueId>,
    },
    SliceMake {
        length: ValueId,
        capacity: ValueId,
    },
    SliceAppend {
        slice: ValueId,
        values: Vec<ValueId>,
        spread: bool,
    },
    SliceRange {
        slice: ValueId,
        lo: ValueId,
        hi: ValueId,
    },
    SliceMeasure {
        slice: ValueId,
        capacity: bool,
    },
    StringIndex {
        base: ValueId,
        index: ValueId,
    },
    StringConcat {
        lhs: ValueId,
        rhs: ValueId,
    },
    Here {
        path: ValueId,
        line: u32,
    },
    StringEqual {
        lhs: ValueId,
        rhs: ValueId,
    },
    StringConvert {
        value: ValueId,
    },
    InterfacePack {
        value: ValueId,
        by_reference: bool,
        table: String,
        keys: Vec<crate::semantic::MethodKey>,
    },
    InterfaceNarrow {
        value: ValueId,
    },
    InterfaceReceiver {
        value: ValueId,
    },
    InterfaceLookup {
        value: ValueId,
        key: crate::semantic::MethodKey,
    },
    AddressOf(Place),
    LocalStorageLive(LocalId),
    Load {
        place: Place,
        access: AccessKind,
    },
    Store {
        place: Place,
        value: ValueId,
        access: AccessKind,
    },
    AggregateCopy {
        destination: Place,
        source: Place,
        access: AccessKind,
    },
    Check(Check),
    Call {
        callee: Callee,
        signature: FunctionType,
        arguments: Vec<ValueId>,
        effects: CallEffects,
    },
}

impl InstructionKind {
    pub fn operands(&self) -> Vec<ValueId> {
        validate_flow::operands(self)
    }

    pub fn effects(&self) -> Effects {
        match self {
            Self::InlineAssembly { .. } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: true,
                calls: false,
            },
            Self::Unary {
                op: UnaryOp::FixedNegate,
                ..
            } => Effects {
                memory: MemoryEffect::None,
                may_trap: true,
                calls: false,
            },
            Self::Constant(_)
            | Self::PackClosure { .. }
            | Self::CaptureEnvironment { .. }
            | Self::Unary { .. }
            | Self::SliceMeasure { .. }
            | Self::InterfacePack {
                by_reference: true, ..
            }
            | Self::InterfaceNarrow { .. }
            | Self::InterfaceReceiver { .. } => Effects::PURE,
            Self::InterfacePack {
                by_reference: false,
                ..
            } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: true,
                calls: true,
            },
            Self::InterfaceLookup { .. } => Effects {
                memory: MemoryEffect::Read,
                may_trap: true,
                calls: false,
            },
            Self::BufferAlloc { .. }
            | Self::MapMake { .. }
            | Self::MapWrite { value: Some(_), .. }
            | Self::SliceMake { .. }
            | Self::SliceAppend { .. }
            | Self::StringConvert { .. }
            | Self::StringConcat { .. }
            | Self::Here { .. } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: true,
                calls: true,
            },
            Self::BufferFree { .. } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: true,
                calls: false,
            },
            Self::MapWrite { value: None, .. } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: false,
                calls: false,
            },
            Self::MapLookup { .. }
            | Self::MapLen { .. }
            | Self::MapNext { .. }
            | Self::StringEqual { .. } => Effects {
                memory: MemoryEffect::Read,
                may_trap: false,
                calls: false,
            },
            Self::BufferLen { .. } | Self::BufferRaw { .. } | Self::StringIndex { .. } => Effects {
                memory: MemoryEffect::Read,
                may_trap: true,
                calls: false,
            },
            Self::SliceRange { .. } => Effects {
                memory: MemoryEffect::None,
                may_trap: true,
                calls: false,
            },
            Self::AddressOf(place) => Effects {
                memory: MemoryEffect::None,
                may_trap: place.requires_ordered_access(),
                calls: false,
            },
            Self::LocalStorageLive(_) => Effects {
                memory: MemoryEffect::Write,
                may_trap: true,
                calls: true,
            },
            Self::Binary { overflow, .. } => Effects {
                memory: MemoryEffect::None,
                may_trap: matches!(overflow, OverflowBehavior::Checked),
                calls: false,
            },
            Self::Cast { behavior, .. } => Effects {
                memory: MemoryEffect::None,
                may_trap: matches!(behavior, CastBehavior::Checked),
                calls: false,
            },
            Self::Load { access, .. } => Effects {
                memory: MemoryEffect::Read,
                may_trap: matches!(access, AccessKind::Ordered),
                calls: false,
            },
            Self::Store { access, .. } => Effects {
                memory: MemoryEffect::Write,
                may_trap: matches!(access, AccessKind::Ordered),
                calls: false,
            },
            Self::AggregateCopy { access, .. } => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: matches!(access, AccessKind::Ordered),
                calls: false,
            },
            Self::Check(_) => Effects {
                memory: MemoryEffect::None,
                may_trap: true,
                calls: false,
            },
            Self::Call { effects, .. } => effects.effects(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminator {
    pub kind: TerminatorKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminatorKind {
    Jump(Edge),
    Branch {
        condition: ValueId,
        then_edge: Edge,
        else_edge: Edge,
    },
    Return(Vec<ValueId>),
    Trap(TrapKind),
    Unreachable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub target: BlockId,
    pub arguments: Vec<ValueId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub base: PlaceBase,
    pub projections: Vec<Projection>,
    pub ty: TypeId,
}

impl Place {
    pub fn requires_ordered_access(&self) -> bool {
        matches!(
            self.base,
            PlaceBase::Pointer(_)
                | PlaceBase::SliceElement { .. }
                | PlaceBase::BufferElement { .. }
        ) || self
            .projections
            .iter()
            .any(|projection| matches!(projection, Projection::Dereference))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceBase {
    BufferElement { handle: ValueId, index: ValueId },
    Local(LocalId),
    Static { symbol: String, ty: TypeId },
    Pointer(ValueId),
    SliceElement { slice: ValueId, index: ValueId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Projection {
    Dereference,
    Field {
        index: u32,
        ty: TypeId,
    },
    Index {
        index: ValueId,
        element: TypeId,
    },
    /// Unchecked element offset from a raw pointer, before field/array projections.
    Offset {
        index: ValueId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Bounds { index: ValueId, length: ValueId },
    SliceBounds { slice: ValueId, index: ValueId },
    NonZero { value: ValueId },
    SignedDivisionOverflow { lhs: ValueId, rhs: ValueId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    Direct(String),
    Indirect(ValueId),
}

pub fn environment_signature(signature: &FunctionType) -> FunctionType {
    let mut signature = signature.clone();
    signature.parameters.insert(0, TypeId::U32);
    signature
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallEffects {
    Unknown,
    Pure,
    ReadOnly,
}

impl CallEffects {
    fn effects(self) -> Effects {
        match self {
            Self::Unknown => Effects {
                memory: MemoryEffect::ReadWrite,
                may_trap: true,
                calls: true,
            },
            Self::Pure => Effects {
                memory: MemoryEffect::None,
                may_trap: false,
                calls: true,
            },
            Self::ReadOnly => Effects {
                memory: MemoryEffect::Read,
                may_trap: true,
                calls: true,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessKind {
    Local,
    Ordered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    pub memory: MemoryEffect,
    pub may_trap: bool,
    pub calls: bool,
}

impl Effects {
    pub const PURE: Self = Self {
        memory: MemoryEffect::None,
        may_trap: false,
        calls: false,
    };

    pub fn is_pure(self) -> bool {
        self == Self::PURE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryEffect {
    None,
    Read,
    Write,
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowBehavior {
    Wrap,
    Checked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastBehavior {
    Infallible,
    Checked,
    ReinterpretBits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    FixedNegate,
    FloatPlus,
    BitNot,
    LogicalNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    BitAnd,
    BitOr,
    BitXor,
    BitAndNot,
    ShiftLeft,
    ShiftRightLogical,
    ShiftRightArithmetic,
    Equal,
    NotEqual,
    LessSigned,
    LessUnsigned,
    LessEqualSigned,
    LessEqualUnsigned,
    GreaterSigned,
    GreaterUnsigned,
    GreaterEqualSigned,
    GreaterEqualUnsigned,
    FloatAdd,
    FloatSubtract,
    FloatMultiply,
    FloatDivide,
    FloatEqual,
    FloatNotEqual,
    FloatLess,
    FloatLessEqual,
    FloatGreater,
    FloatGreaterEqual,
}

impl BinaryOp {
    pub(crate) fn is_bitwise(self) -> bool {
        matches!(
            self,
            Self::BitAnd | Self::BitOr | Self::BitXor | Self::BitAndNot
        )
    }

    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Equal
                | Self::NotEqual
                | Self::LessSigned
                | Self::LessUnsigned
                | Self::LessEqualSigned
                | Self::LessEqualUnsigned
                | Self::GreaterSigned
                | Self::GreaterUnsigned
                | Self::GreaterEqualSigned
                | Self::GreaterEqualUnsigned
                | Self::FloatEqual
                | Self::FloatNotEqual
                | Self::FloatLess
                | Self::FloatLessEqual
                | Self::FloatGreater
                | Self::FloatGreaterEqual
        )
    }

    pub fn is_shift(self) -> bool {
        matches!(
            self,
            Self::ShiftLeft | Self::ShiftRightLogical | Self::ShiftRightArithmetic
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constant {
    Zero(TypeId),
    Integer {
        bits: u64,
        ty: TypeId,
    },
    Float32 {
        bits: u32,
        ty: TypeId,
    },
    NumericBits {
        bits: u64,
        ty: TypeId,
    },
    Bool {
        value: bool,
        ty: TypeId,
    },
    Nil(TypeId),
    StringBytes {
        bytes: Vec<u8>,
        ty: TypeId,
    },
    Function {
        symbol: String,
        signature: FunctionType,
        ty: TypeId,
    },
}

impl Constant {
    pub fn ty(&self) -> TypeId {
        match self {
            Self::Zero(ty)
            | Self::Integer { ty, .. }
            | Self::Float32 { ty, .. }
            | Self::NumericBits { ty, .. }
            | Self::Bool { ty, .. }
            | Self::Nil(ty)
            | Self::StringBytes { ty, .. }
            | Self::Function { ty, .. } => *ty,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstructionId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrapKind {
    Bounds,
    DivisionByZero,
    SignedDivisionOverflow,
    InvalidConversion,
    FixedPointOverflow,
    StackOverflow,
    Explicit(String),
}

pub(crate) fn cast_behavior(types: &TypeTable, from: TypeId, to: TypeId) -> CastBehavior {
    let from_base = types.underlying_id(from);
    let to_base = types.underlying_id(to);
    if from_base != to_base
        && (types.fixed_fraction(to).is_some()
            || types.is_integer(to) && !types.is_integer(from) && types.is_numeric(from)
            || from_base == Some(TypeId::F64) && to_base == Some(TypeId::F32))
    {
        CastBehavior::Checked
    } else {
        CastBehavior::Infallible
    }
}
