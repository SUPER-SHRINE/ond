use std::collections::BTreeMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::project::PackageId;
use crate::source::Span;

/// Target-neutral runtime operations; allocation layout is resolved downstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intrinsic {
    New(TypeId),
    Alloc(TypeId),
    Free,
}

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
}

impl fmt::Display for TypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "type#{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeTable {
    definitions: Vec<TypeDefinition>,
    generic_instances: BTreeMap<TypeId, GenericInstance>,
    struct_layout_sites: Vec<StructLayoutSite>,
    struct_layout_queries: Vec<(TypeId, Span)>,
    records_struct_layout_sites: bool,
    struct_layout_specialization: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct StructLayoutSite {
    pub(crate) id: TypeId,
    pub(crate) span: Span,
    pub(crate) requests: Vec<Span>,
    pub(crate) specialization: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericInstance {
    pub declaration: String,
    pub arguments: Vec<TypeId>,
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
            if let Some(instance) = self.generic_instances.get_mut(&definition.id) {
                // Generic declarations use logical owners, while their span is
                // the application site and may belong to another package.
                if let Some(suffix) = instance.declaration.strip_prefix("..") {
                    instance.declaration = format!("{name}.{suffix}");
                    if let Some(old) = &mut definition.name
                        && let Some(suffix) = old.strip_prefix("..")
                    {
                        *old = format!("{name}.{suffix}");
                    }
                }
                continue;
            }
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
            generic_instances: BTreeMap::new(),
            struct_layout_sites: Vec::new(),
            struct_layout_queries: Vec::new(),
            records_struct_layout_sites: true,
            struct_layout_specialization: None,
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
        ] {
            table.push(Some(name.to_string()), kind, Span::synthetic());
        }
        table
    }

    pub fn definitions(&self) -> &[TypeDefinition] {
        &self.definitions
    }

    pub(crate) fn record_struct_layout_site(
        &mut self,
        id: TypeId,
        span: Span,
        requests: Vec<Span>,
    ) {
        self.struct_layout_sites.push(StructLayoutSite {
            id,
            span,
            requests,
            specialization: self.struct_layout_specialization.clone(),
        });
    }

    pub(crate) fn set_struct_layout_specialization(&mut self, specialization: Option<&str>) {
        self.struct_layout_specialization = specialization.map(Arc::from);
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

    pub(crate) fn records_struct_layout_sites(&self) -> bool {
        self.records_struct_layout_sites
    }

    pub(crate) fn set_struct_layout_site_recording(&mut self, enabled: bool) -> bool {
        std::mem::replace(&mut self.records_struct_layout_sites, enabled)
    }

    pub(crate) fn record_struct_layout_query(&mut self, id: TypeId, span: Span) {
        if self.records_struct_layout_sites
            && let Some(underlying) = self.underlying_id(id)
        {
            self.struct_layout_queries.push((underlying, span));
        }
    }

    pub(crate) fn take_struct_layout_queries(&mut self) -> Vec<(TypeId, Span)> {
        std::mem::take(&mut self.struct_layout_queries)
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

    pub fn reserve_generic_defined(
        &mut self,
        name: String,
        declaration: String,
        arguments: Vec<TypeId>,
        span: Span,
    ) -> TypeId {
        let id = self.reserve_defined(name, span);
        self.generic_instances.insert(
            id,
            GenericInstance {
                declaration,
                arguments,
            },
        );
        id
    }

    pub fn generic_instance(&self, id: TypeId) -> Option<&GenericInstance> {
        self.generic_instances.get(&id)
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

    pub fn is_numeric(&self, id: TypeId) -> bool {
        self.is_integer(id) || self.is_float(id) || self.fixed_fraction(id).is_some()
    }

    pub fn display(&self, id: TypeId) -> TypeDisplay<'_> {
        TypeDisplay { table: self, id }
    }

    /// Ond v1 data layout. Kagura is a 32-bit target and every scalar has a
    /// natural alignment no greater than four bytes.
    pub fn size_align(&self, id: TypeId) -> Result<(u32, u32), &'static str> {
        self.size_align_with_cause(id)
            .map_err(|(_, message)| message)
    }

    pub(crate) fn size_align_with_cause(
        &self,
        id: TypeId,
    ) -> Result<(u32, u32), (TypeId, &'static str)> {
        fn align(value: u32, alignment: u32) -> Option<u32> {
            value
                .checked_add(alignment - 1)
                .map(|value| value & !(alignment - 1))
        }
        fn visit(
            table: &TypeTable,
            id: TypeId,
            depth: usize,
        ) -> Result<(u32, u32), (TypeId, &'static str)> {
            if depth > table.definitions.len() {
                return Err((id, "recursive value layout"));
            }
            match table.underlying_kind(id) {
                Some(TypeKind::Bool | TypeKind::U8 | TypeKind::I8) => Ok((1, 1)),
                Some(TypeKind::U16 | TypeKind::I16) => Ok((2, 2)),
                Some(
                    TypeKind::U32
                    | TypeKind::I32
                    | TypeKind::F32
                    | TypeKind::Q16
                    | TypeKind::Pointer(_)
                    | TypeKind::RawPointer(_)
                    | TypeKind::Function(_),
                ) => Ok((4, 4)),
                Some(TypeKind::U64 | TypeKind::I64 | TypeKind::F64 | TypeKind::Q32) => Ok((8, 4)),
                Some(TypeKind::Array { length, element }) => {
                    let (size, alignment) = visit(table, *element, depth + 1)?;
                    Ok((
                        size.checked_mul(*length)
                            .ok_or((id, "array layout overflow"))?,
                        alignment,
                    ))
                }
                Some(TypeKind::Struct(structure)) => {
                    let overflow = (id, "struct layout overflow");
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
                    Err((id, "type layout is unavailable"))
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
    Defined { underlying: TypeId },
    RawPointer(TypeId),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionType {
    pub parameters: Vec<TypeId>,
    pub returns: Vec<TypeId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructType {
    pub fields: Vec<StructField>,
}

#[derive(Debug, Clone)]
pub struct StructField {
    pub name: String,
    pub ty: TypeId,
    /// Private names are package-qualified; exported names have no owner.
    pub private_owner: Option<PackageId>,
    /// Diagnostic origin only, never part of structural type identity.
    pub span: Span,
}

impl PartialEq for StructField {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.ty == other.ty && self.private_owner == other.private_owner
    }
}

impl Eq for StructField {}

impl Hash for StructField {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.ty.hash(state);
        self.private_owner.hash(state);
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
        if let Some(instance) = self.table.generic_instance(self.id) {
            let declaration = instance
                .declaration
                .strip_prefix("..")
                .unwrap_or(&instance.declaration);
            let arguments = instance
                .arguments
                .iter()
                .map(|argument| self.table.display(*argument).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return write!(f, "{declaration}[{arguments}]");
        }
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
            TypeKind::Pointer(inner) => write!(f, "*{}", self.table.display(*inner)),
            TypeKind::RawPointer(inner) => write!(f, "raw *{}", self.table.display(*inner)),
            TypeKind::Function(signature) => {
                let parameters = signature
                    .parameters
                    .iter()
                    .map(|ty| self.table.display(*ty).to_string())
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
            TypeKind::Array { length, element } => {
                write!(f, "[{length}]{}", self.table.display(*element))
            }
            TypeKind::Struct(_) => write!(f, "struct#{}", self.id.0),
            TypeKind::Defined { underlying } => self.table.display(*underlying).fmt(f),
        }
    }
}
