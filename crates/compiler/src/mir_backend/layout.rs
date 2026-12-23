//! Natural target layout and Direct/Indirect ABI plans; unsupported types fail closed.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarLayout {
    pub size: u32,
    pub alignment: u32,
    pub signed: bool,
    pub boolean: bool,
}
pub fn scalar(
    types: &mir::TypeTable,
    ty: mir::TypeId,
    span: Span,
) -> Result<ScalarLayout, Diagnostic> {
    use mir::TypeKind::*;
    let (size, signed, boolean) = match types.underlying_kind(ty) {
        Some(Bool) => (1, false, true),
        Some(U8) => (1, false, false),
        Some(I8) => (1, true, false),
        Some(U16) => (2, false, false),
        Some(I16) => (2, true, false),
        Some(U32) => (4, false, false),
        Some(I32) => (4, true, false),
        Some(F32) => (4, false, false),
        Some(Q16) => (4, true, false),
        Some(U64 | F64 | Pointer(_) | Function(_)) => (8, false, false),
        Some(I64 | Q32) => (8, true, false),
        Some(Slice(_)) => (16, false, false),
        Some(String | Interface(_)) => (12, false, false),
        Some(RawPointer(_) | Map { .. } | Buffer) => (4, false, false),
        _ => {
            return Err(error(
                span,
                format!("unsupported scalar type {}", types.display(ty)),
            ));
        }
    };
    Ok(ScalarLayout {
        size,
        alignment: size.min(4),
        signed,
        boolean,
    })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {
    Register(u8),
    Stack(u32),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbiPlan {
    pub arguments: Vec<Argument>,
    pub stack_bytes: u32,
    pub result: Option<u8>,
    pub hidden: Option<Argument>,
    pub return_offsets: Vec<u32>,
    pub return_bytes: u32,
}

pub(super) fn call_abi(
    types: &mir::TypeTable,
    callee: &mir::Callee,
    signature: &mir::FunctionType,
    span: Span,
) -> Result<AbiPlan, Diagnostic> {
    match callee {
        mir::Callee::Direct(_) => abi(types, signature, span),
        mir::Callee::Indirect(_) => abi(types, &mir::environment_signature(signature), span),
    }
}

pub fn abi(
    types: &mir::TypeTable,
    signature: &mir::FunctionType,
    span: Span,
) -> Result<AbiPlan, Diagnostic> {
    for ty in signature.parameters.iter().chain(&signature.returns) {
        data(types, *ty, span)?;
    }
    let memory = signature.returns.iter().any(|t| aggregate(types, *t))
        || signature
            .returns
            .iter()
            .map(|ty| words(types, *ty))
            .sum::<u32>()
            > 4;
    let mut return_offsets = Vec::new();
    let mut return_bytes = 0;
    if memory {
        let mut alignment = 1;
        for ty in &signature.returns {
            let d = data(types, *ty, span)?;
            alignment = alignment.max(d.alignment);
            return_bytes = align(return_bytes, d.alignment, span)?;
            return_offsets.push(return_bytes);
            return_bytes = return_bytes
                .checked_add(d.size)
                .ok_or_else(|| error(span, "return area overflow"))?;
        }
        return_bytes = align(return_bytes, alignment, span)?;
    }
    let mut registers = if memory { 2 } else { 1 };
    let mut stack_bytes = 0u32;
    let mut arguments = Vec::new();
    for ty in &signature.parameters {
        let count = words(types, *ty);
        if registers + count <= 7 {
            arguments.extend((registers..registers + count).map(|r| Argument::Register(r as u8)));
            registers += count;
        } else {
            registers = 7;
            let end = stack_bytes
                .checked_add(count * 4)
                .ok_or_else(|| error(span, "argument area too large"))?;
            arguments.extend((stack_bytes..end).step_by(4).map(Argument::Stack));
            stack_bytes = end;
        }
    }
    Ok(AbiPlan {
        arguments,
        stack_bytes,
        result: (!memory && !signature.returns.is_empty()).then_some(1),
        hidden: memory.then_some(Argument::Register(1)),
        return_offsets,
        return_bytes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLayout {
    pub size: u32,
    pub alignment: u32,
    pub fields: Vec<u32>,
}
pub(super) fn words(types: &mir::TypeTable, ty: mir::TypeId) -> u32 {
    match types.underlying_kind(ty) {
        Some(mir::TypeKind::Slice(_)) => 4,
        Some(mir::TypeKind::String | mir::TypeKind::Interface(_)) => 3,
        Some(
            mir::TypeKind::U64
            | mir::TypeKind::I64
            | mir::TypeKind::F64
            | mir::TypeKind::Q32
            | mir::TypeKind::Pointer(_)
            | mir::TypeKind::Function(_),
        ) => 2,
        _ => 1,
    }
}

pub fn aggregate(types: &mir::TypeTable, ty: mir::TypeId) -> bool {
    matches!(
        types.underlying_kind(ty),
        Some(mir::TypeKind::Array { .. } | mir::TypeKind::Struct(_))
    )
}
pub(super) fn copy_by_leaves(types: &mir::TypeTable, ty: mir::TypeId) -> bool {
    aggregate(types, ty)
        || matches!(
            types.underlying_kind(ty),
            Some(mir::TypeKind::String | mir::TypeKind::Slice(_) | mir::TypeKind::Interface(_))
        )
}
pub(super) fn align(n: u32, a: u32, span: Span) -> Result<u32, Diagnostic> {
    n.checked_add(a - 1)
        .map(|n| n & !(a - 1))
        .ok_or_else(|| error(span, "layout overflow"))
}
pub fn data(types: &mir::TypeTable, ty: mir::TypeId, span: Span) -> Result<DataLayout, Diagnostic> {
    fn visit(
        types: &mir::TypeTable,
        ty: mir::TypeId,
        span: Span,
        depth: usize,
    ) -> Result<DataLayout, Diagnostic> {
        if depth > types.definitions().len() {
            return Err(error(span, "recursive value layout"));
        }
        let mut d = DataLayout {
            size: 0,
            alignment: 1,
            fields: vec![],
        };
        match types.underlying_kind(ty) {
            Some(mir::TypeKind::Array { length, element }) => {
                let e = visit(types, *element, span, depth + 1)?;
                d.size = e
                    .size
                    .checked_mul(*length)
                    .ok_or_else(|| error(span, "array layout overflow"))?;
                d.alignment = e.alignment;
            }
            Some(mir::TypeKind::Struct(s)) => {
                for f in &s.fields {
                    let e = visit(types, f.ty, span, depth + 1)?;
                    d.size = align(d.size, e.alignment, span)?;
                    d.fields.push(d.size);
                    d.size = d
                        .size
                        .checked_add(e.size)
                        .ok_or_else(|| error(span, "struct layout overflow"))?;
                    d.alignment = d.alignment.max(e.alignment);
                }
                d.size = align(d.size, d.alignment, span)?;
            }
            _ => {
                let s = scalar(types, ty, span)?;
                d.size = s.size;
                d.alignment = s.alignment;
            }
        }
        Ok(d)
    }
    visit(types, ty, span, 0)
}

/// Scalar leaves in declaration/index order; never accesses padding.
pub(super) fn leaves(
    types: &mir::TypeTable,
    ty: mir::TypeId,
    span: Span,
) -> Result<Vec<(u32, ScalarLayout)>, Diagnostic> {
    fn walk(
        types: &mir::TypeTable,
        ty: mir::TypeId,
        offset: u32,
        span: Span,
        out: &mut Vec<(u32, ScalarLayout)>,
    ) -> Result<(), Diagnostic> {
        let d = data(types, ty, span)?;
        if d.size == 0 {
            return Ok(());
        }
        match types.underlying_kind(ty) {
            Some(mir::TypeKind::Array { length, element }) => {
                let stride = data(types, *element, span)?.size;
                for i in 0..*length {
                    walk(types, *element, offset + i * stride, span, out)?;
                }
            }
            Some(mir::TypeKind::Struct(s)) => {
                for (f, o) in s.fields.iter().zip(d.fields) {
                    walk(types, f.ty, offset + o, span, out)?;
                }
            }
            Some(mir::TypeKind::String | mir::TypeKind::Slice(_) | mir::TypeKind::Interface(_)) => {
                let word = scalar(types, mir::TypeId::U32, span)?;
                out.extend((0..words(types, ty)).map(|i| (offset + 4 * i, word)));
            }
            _ => out.push((offset, scalar(types, ty, span)?)),
        }
        Ok(())
    }
    let mut out = vec![];
    walk(types, ty, 0, span, &mut out)?;
    Ok(out)
}
