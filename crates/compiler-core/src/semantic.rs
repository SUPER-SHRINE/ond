use std::fmt;
use std::hash::{Hash, Hasher};

use crate::project::PackageId;
use crate::source::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

impl TypeId {
    pub const BOOL: Self = Self(0);
    pub const U8: Self = Self(1);
    pub const I8: Self = Self(2);
    pub const U16: Self = Self(3);
    pub const I16: Self = Self(4);
    pub const U32: Self = Self(5);
    pub const I32: Self = Self(6);
    pub const F32: Self = Self(7);
    pub const U64: Self = Self(8);
    pub const I64: Self = Self(9);
    pub const F64: Self = Self(10);
    pub const Q16: Self = Self(11);
    pub const Q32: Self = Self(12);
    pub const STRING: Self = Self(13);
    pub const BUFFER: Self = Self(14);
}

impl fmt::Display for TypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "type#{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeTable {
    definitions: Vec<TypeDefinition>,
    struct_layout_sites: Vec<StructLayoutSite>,
    records_struct_layout_sites: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct StructLayoutSite {
    pub(crate) id: TypeId,
    pub(crate) span: Span,
}

impl Default for TypeTable {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeTable {
    pub(crate) fn name_logical_root(
        &mut self,
        files: &std::collections::BTreeSet<crate::source::FileId>,
        name: &str,
    ) {
        for definition in &mut self.definitions {
            if !files.contains(&definition.span.file) {
                continue;
            }
            if let Some(old) = &mut definition.name
                && let Some(suffix) = old.strip_prefix("main.")
            {
                *old = format!("{name}.{suffix}");
            }
        }
    }
    pub fn new() -> Self {
        let mut table = Self {
            definitions: Vec::new(),
            struct_layout_sites: Vec::new(),
            records_struct_layout_sites: true,
        };
        for (name, kind) in [
            ("bool", TypeKind::Bool),
            ("u8", TypeKind::U8),
            ("i8", TypeKind::I8),
            ("u16", TypeKind::U16),
            ("i16", TypeKind::I16),
            ("u32", TypeKind::U32),
            ("i32", TypeKind::I32),
            ("f32", TypeKind::F32),
            ("u64", TypeKind::U64),
            ("i64", TypeKind::I64),
            ("f64", TypeKind::F64),
            ("q16", TypeKind::Q16),
            ("q32", TypeKind::Q32),
            ("string", TypeKind::String),
            ("buffer", TypeKind::Buffer),
        ] {
            table.push(Some(name.to_string()), kind, Span::synthetic());
        }
        table
    }

    pub fn definitions(&self) -> &[TypeDefinition] {
        &self.definitions
    }

    pub(crate) fn record_struct_layout_site(&mut self, id: TypeId, span: Span) {
        // Interning ignores spans. Keep each use's diagnostic origin separately.
        if self.records_struct_layout_sites {
            self.struct_layout_sites.push(StructLayoutSite { id, span });
        }
    }

    pub(crate) fn take_struct_layout_sites(&mut self) -> Vec<StructLayoutSite> {
        std::mem::take(&mut self.struct_layout_sites)
    }

    pub(crate) fn without_struct_layout_sites<T>(
        &mut self,
        resolve: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let recording = self.set_struct_layout_site_recording(false);
        let result = resolve(self);
        self.set_struct_layout_site_recording(recording);
        result
    }

    pub(crate) fn set_struct_layout_site_recording(&mut self, enabled: bool) -> bool {
        std::mem::replace(&mut self.records_struct_layout_sites, enabled)
    }

    pub fn get(&self, id: TypeId) -> Option<&TypeDefinition> {
        self.definitions.get(id.0 as usize)
    }

    pub fn find_named(&self, name: &str) -> Option<TypeId> {
        self.definitions
            .iter()
            .find(|definition| definition.name.as_deref() == Some(name))
            .map(|definition| definition.id)
    }

    pub fn kind(&self, id: TypeId) -> Option<&TypeKind> {
        self.get(id).map(|definition| &definition.kind)
    }

    pub fn reserve_defined(&mut self, name: String, span: Span) -> TypeId {
        self.push(Some(name), TypeKind::Pending, span)
    }

    pub fn define(&mut self, id: TypeId, kind: TypeKind) {
        let definition = self
            .definitions
            .get_mut(id.0 as usize)
            .expect("reserved type id must exist");
        definition.kind = kind;
    }

    pub fn intern(&mut self, kind: TypeKind, span: Span) -> TypeId {
        if let Some(definition) = self
            .definitions
            .iter()
            .find(|definition| definition.name.is_none() && definition.kind == kind)
        {
            return definition.id;
        }
        self.push(None, kind, span)
    }

    pub fn pointer(&mut self, pointee: TypeId, span: Span) -> TypeId {
        self.intern(TypeKind::Pointer(pointee), span)
    }

    pub fn function(&mut self, signature: FunctionType, span: Span) -> TypeId {
        self.intern(TypeKind::Function(signature), span)
    }

    pub fn underlying_id(&self, mut id: TypeId) -> Option<TypeId> {
        let mut remaining = self.definitions.len() + 1;
        while remaining > 0 {
            match self.kind(id)? {
                TypeKind::Defined { underlying } => id = *underlying,
                TypeKind::Pending => return None,
                _ => return Some(id),
            }
            remaining -= 1;
        }
        None
    }

    pub fn underlying_kind(&self, id: TypeId) -> Option<&TypeKind> {
        self.kind(self.underlying_id(id)?)
    }

    pub(crate) fn fixed_bitwise_mask(&self, id: TypeId) -> Option<TypeId> {
        match self.underlying_kind(id) {
            Some(TypeKind::Q16) => Some(TypeId::U32),
            Some(TypeKind::Q32) => Some(TypeId::U64),
            _ => None,
        }
    }

    pub(crate) fn allows_fixed_bit_cast(&self, from: TypeId, to: TypeId) -> bool {
        use TypeKind::*;
        matches!(
            (self.underlying_kind(from), self.underlying_kind(to)),
            (Some(Q16), Some(U32 | I32))
                | (Some(U32 | I32), Some(Q16))
                | (Some(Q32), Some(U64 | I64))
                | (Some(U64 | I64), Some(Q32))
        )
    }

    pub fn is_integer(&self, id: TypeId) -> bool {
        matches!(
            self.underlying_kind(id),
            Some(
                TypeKind::U8
                    | TypeKind::I8
                    | TypeKind::U16
                    | TypeKind::I16
                    | TypeKind::U32
                    | TypeKind::I32
                    | TypeKind::U64
                    | TypeKind::I64
            )
        )
    }

    pub(crate) fn is_raw_pointer(&self, id: TypeId) -> bool {
        matches!(self.underlying_kind(id), Some(TypeKind::RawPointer(_)))
    }

    pub(crate) fn allows_raw_pointer_cast(&self, from: TypeId, to: TypeId) -> bool {
        (from == TypeId::U32 && self.is_raw_pointer(to))
            || (self.is_raw_pointer(from) && to == TypeId::U32)
            || self.underlying_id(from) == self.underlying_id(to)
    }

    pub(crate) fn is_raw_memory_scalar(&self, id: TypeId) -> bool {
        matches!(
            self.underlying_kind(id),
            Some(
                TypeKind::Bool
                    | TypeKind::U8
                    | TypeKind::I8
                    | TypeKind::U16
                    | TypeKind::I16
                    | TypeKind::U32
                    | TypeKind::I32
                    | TypeKind::F32
                    | TypeKind::Q16
            )
        )
    }

    pub fn is_signed_integer(&self, id: TypeId) -> bool {
        matches!(
            self.underlying_kind(id),
            Some(TypeKind::I8 | TypeKind::I16 | TypeKind::I32 | TypeKind::I64)
        )
    }

    pub fn is_float(&self, id: TypeId) -> bool {
        matches!(
            self.underlying_kind(id),
            Some(TypeKind::F32 | TypeKind::F64)
        )
    }

    pub fn fixed_fraction(&self, id: TypeId) -> Option<u32> {
        match self.underlying_kind(id)? {
            TypeKind::Q16 => Some(16),
            TypeKind::Q32 => Some(32),
            _ => None,
        }
    }

    pub fn is_map_key(&self, ty: TypeId) -> bool {
        self.supports_value_equality(ty)
    }

    /// Built-in equality between arbitrary values of one exact type.
    pub(crate) fn supports_value_equality(&self, ty: TypeId) -> bool {
        fn visit(
            table: &TypeTable,
            id: TypeId,
            seen: &mut std::collections::BTreeMap<TypeId, bool>,
        ) -> bool {
            if let Some(result) = seen.get(&id) {
                return *result;
            }
            // A direct aggregate cycle is invalid. Pointer leaves stop traversal.
            seen.insert(id, false);
            let result = match table.underlying_kind(id) {
                Some(TypeKind::Array { element, .. }) => visit(table, *element, seen),
                Some(TypeKind::Struct(shape)) => shape
                    .fields
                    .iter()
                    .all(|field| visit(table, field.ty, seen)),
                Some(TypeKind::Bool | TypeKind::String | TypeKind::Pointer(_)) => true,
                _ => table.is_numeric(id),
            };
            seen.insert(id, result);
            result
        }

        visit(self, ty, &mut std::collections::BTreeMap::new())
    }

    pub fn is_numeric(&self, id: TypeId) -> bool {
        self.is_integer(id) || self.is_float(id) || self.fixed_fraction(id).is_some()
    }

    pub fn display(&self, id: TypeId) -> TypeDisplay<'_> {
        TypeDisplay { table: self, id }
    }

    /// Ond v1 data layout. Kagura is a 32-bit target and every scalar has a
    /// natural alignment no greater than four bytes.
    pub fn size_align(&self, id: TypeId) -> Result<(u32, u32), &'static str> {
        fn align(value: u32, alignment: u32) -> Option<u32> {
            value
                .checked_add(alignment - 1)
                .map(|value| value & !(alignment - 1))
        }
        fn visit(table: &TypeTable, id: TypeId, depth: usize) -> Result<(u32, u32), &'static str> {
            if depth > table.definitions.len() {
                return Err("recursive value layout");
            }
            match table.underlying_kind(id) {
                Some(TypeKind::Bool | TypeKind::U8 | TypeKind::I8) => Ok((1, 1)),
                Some(TypeKind::U16 | TypeKind::I16) => Ok((2, 2)),
                Some(
                    TypeKind::U32
                    | TypeKind::I32
                    | TypeKind::F32
                    | TypeKind::Q16
                    | TypeKind::RawPointer(_),
                ) => Ok((4, 4)),
                Some(
                    TypeKind::U64
                    | TypeKind::I64
                    | TypeKind::F64
                    | TypeKind::Q32
                    | TypeKind::Pointer(_)
                    | TypeKind::Function(_),
                ) => Ok((8, 4)),
                Some(TypeKind::Slice(_)) => Ok((16, 4)),
                Some(TypeKind::Map { .. } | TypeKind::Buffer) => Ok((4, 4)),
                Some(TypeKind::String) => Ok((12, 4)),
                Some(TypeKind::Interface(_)) => Ok((12, 4)),
                Some(TypeKind::Array { length, element }) => {
                    let (size, alignment) = visit(table, *element, depth + 1)?;
                    Ok((
                        size.checked_mul(*length).ok_or("array layout overflow")?,
                        alignment,
                    ))
                }
                Some(TypeKind::Struct(structure)) => {
                    let overflow = "struct layout overflow";
                    let mut size = 0u32;
                    let mut structure_alignment = 1u32;
                    for field in &structure.fields {
                        let (field_size, field_alignment) = visit(table, field.ty, depth + 1)?;
                        size = align(size, field_alignment).ok_or(overflow)?;
                        size = size.checked_add(field_size).ok_or(overflow)?;
                        structure_alignment = structure_alignment.max(field_alignment);
                    }
                    Ok((
                        align(size, structure_alignment).ok_or(overflow)?,
                        structure_alignment,
                    ))
                }
                Some(TypeKind::Pending | TypeKind::Defined { .. }) | None => {
                    Err("type layout is unavailable")
                }
            }
        }
        visit(self, id, 0)
    }

    fn push(&mut self, name: Option<String>, kind: TypeKind, span: Span) -> TypeId {
        let id = TypeId(self.definitions.len() as u32);
        self.definitions.push(TypeDefinition {
            id,
            name,
            kind,
            span,
        });
        id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDefinition {
    pub id: TypeId,
    pub name: Option<String>,
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeKind {
    Pending,
    Bool,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
    U64,
    I64,
    F64,
    Q16,
    Q32,
    Pointer(TypeId),
    Function(FunctionType),
    Array { length: u32, element: TypeId },
    Struct(StructType),
    Interface(Vec<InterfaceMethod>),
    Defined { underlying: TypeId },
    RawPointer(TypeId),
    Slice(TypeId),
    Map { key: TypeId, value: TypeId },
    String,
    Buffer,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionType {
    pub parameters: Vec<TypeId>,
    pub returns: Vec<TypeId>,
    /// The final ABI parameter is a slice when source calls accept a variadic tail.
    pub variadic: bool,
}

impl FunctionType {
    pub(crate) fn same_abi(&self, other: &Self) -> bool {
        self.parameters == other.parameters && self.returns == other.returns
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MethodKey {
    pub name: String,
    pub private_owner: Option<String>,
}

impl MethodKey {
    pub(crate) fn new(name: &str, package: &str) -> Self {
        Self {
            name: name.into(),
            private_owner: (!name.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
                .then(|| package.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InterfaceMethod {
    pub key: MethodKey,
    pub signature: FunctionType,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructType {
    pub fields: Vec<StructField>,
}

#[derive(Debug, Clone)]
pub struct StructField {
    pub name: String,
    pub ty: TypeId,
    pub embedded: bool,
    /// Private names are package-qualified; exported names have no owner.
    pub private_owner: Option<PackageId>,
    /// Diagnostic origin only, never part of structural type identity.
    pub span: Span,
}

impl PartialEq for StructField {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.ty == other.ty
            && self.private_owner == other.private_owner
            && self.embedded == other.embedded
    }
}

impl Eq for StructField {}

impl Hash for StructField {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.ty.hash(state);
        self.private_owner.hash(state);
        self.embedded.hash(state);
    }
}

pub struct TypeDisplay<'a> {
    table: &'a TypeTable,
    id: TypeId,
}

impl fmt::Display for TypeDisplay<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(definition) = self.table.get(self.id) else {
            return write!(f, "<invalid-type#{}>", self.id.0);
        };
        if let Some(name) = &definition.name {
            return f.write_str(name);
        }
        match &definition.kind {
            TypeKind::Pending => write!(f, "<pending-type#{}>", self.id.0),
            TypeKind::Bool => f.write_str("bool"),
            TypeKind::U8 => f.write_str("u8"),
            TypeKind::I8 => f.write_str("i8"),
            TypeKind::U16 => f.write_str("u16"),
            TypeKind::I16 => f.write_str("i16"),
            TypeKind::U32 => f.write_str("u32"),
            TypeKind::I32 => f.write_str("i32"),
            TypeKind::F32 => f.write_str("f32"),
            TypeKind::U64 => f.write_str("u64"),
            TypeKind::I64 => f.write_str("i64"),
            TypeKind::F64 => f.write_str("f64"),
            TypeKind::Q16 => f.write_str("q16"),
            TypeKind::Q32 => f.write_str("q32"),
            TypeKind::String => f.write_str("string"),
            TypeKind::Buffer => f.write_str("buffer"),
            TypeKind::Pointer(inner) => write!(f, "*{}", self.table.display(*inner)),
            TypeKind::RawPointer(inner) => write!(f, "raw *{}", self.table.display(*inner)),
            TypeKind::Function(signature) => {
                let parameters = signature
                    .parameters
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| {
                        if signature.variadic
                            && index + 1 == signature.parameters.len()
                            && let Some(TypeKind::Slice(element)) = self.table.kind(*ty)
                        {
                            return format!("...{}", self.table.display(*element));
                        }
                        self.table.display(*ty).to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let returns = signature
                    .returns
                    .iter()
                    .map(|ty| self.table.display(*ty).to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "func({parameters}) -> ({returns})")
            }
            TypeKind::Map { key, value } => write!(
                f,
                "map[{}]{}",
                self.table.display(*key),
                self.table.display(*value)
            ),
            TypeKind::Slice(element) => write!(f, "[]{}", self.table.display(*element)),
            TypeKind::Interface(_) => f.write_str("interface"),
            TypeKind::Array { length, element } => {
                write!(f, "[{length}]{}", self.table.display(*element))
            }
            TypeKind::Struct(_) => write!(f, "struct#{}", self.id.0),
            TypeKind::Defined { underlying } => self.table.display(*underlying).fmt(f),
        }
    }
}
