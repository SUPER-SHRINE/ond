//! Stack storage for values, caller-owned arguments and return areas.
use super::*;
use std::collections::BTreeMap;
pub(super) struct CallFrame {
    pub arguments: Vec<Option<u32>>,
    pub returns: u32,
}
pub(super) struct Frame {
    pub size: u32,
    locals: Vec<Option<u32>>,
    pub promoted: std::collections::BTreeSet<mir::LocalId>,
    pub initializer: initialization::Plan,
    pub backing: gc::backing::Plan,
    pub temporary_head: Option<u32>,
    pub values: Vec<u32>,
    pub edges: Vec<u32>,
    pub ra: u32,
    pub incoming: Vec<u32>,
    pub scratch: u32,
    pub calls: BTreeMap<mir::InstructionId, CallFrame>,
}
impl Frame {
    pub fn local(&self, id: mir::LocalId) -> u32 {
        self.locals[id.0 as usize].expect("materialized local")
    }
    pub fn value(&self, id: mir::ValueId) -> u32 {
        debug_assert!(!self.initializer.inlined(id));
        self.values[id.0 as usize]
    }
    pub fn new(
        f: &mir::Function,
        types: &mir::TypeTable,
        abi: &layout::AbiPlan,
        private_copies: &private_array_copy::Plan,
        noescape: &gc::escape::NoEscape,
        package_initializer: bool,
    ) -> Result<Self, Diagnostic> {
        let promoted = gc::promoted(types, f, noescape, package_initializer);
        let initializer = if package_initializer {
            initialization::Plan::new(types, f, &promoted)
        } else {
            initialization::Plan::default()
        };
        let backing = gc::backing::Plan::new(types, f, noescape);
        let mut cursor = 0;
        for i in f.blocks.iter().flat_map(|b| &b.instructions) {
            if matches!(i.kind, mir::InstructionKind::InlineAssembly { .. }) {
                // asm中にcallはないのでoutgoing領域をstagingとして共用する。
                cursor = cursor.max(128);
            }
            if let mir::InstructionKind::Call {
                callee, signature, ..
            } = &i.kind
            {
                cursor =
                    cursor.max(layout::call_abi(types, callee, signature, i.span)?.stack_bytes);
            }
        }
        fn reserve(c: &mut u32, size: u32, span: Span) -> Result<u32, Diagnostic> {
            *c = layout::align(*c, 4, span)?;
            let at = *c;
            *c = c
                .checked_add(size.max(1))
                .ok_or_else(|| error(span, "frame overflow"))?;
            Ok(at)
        }
        let mut slot = |ty, span| -> Result<u32, Diagnostic> {
            reserve(
                &mut cursor,
                layout::data(types, ty, span)?.size.max(4),
                span,
            )
        };
        let locals = f
            .locals
            .iter()
            .map(|l| {
                if private_copies.eliminated_locals.contains(&l.id) {
                    Ok(None)
                } else if promoted.contains(&l.id) {
                    slot(mir::TypeId::U32, l.span).map(Some)
                } else {
                    slot(l.ty, l.span).map(Some)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let values = f
            .values
            .iter()
            .map(|v| {
                if initializer.inlined(v.id) {
                    Ok(0)
                } else if let Some(local) = private_copies.direct_loads.get(&v.id) {
                    Ok(locals[local.0 as usize].expect("materialized direct load destination"))
                } else {
                    slot(v.ty, v.span)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let edges = f
            .values
            .iter()
            .map(|v| {
                // Edges use slots only for block parameters. A forwarded load
                // result cannot be a block parameter.
                if initializer.inlined(v.id) || private_copies.direct_loads.contains_key(&v.id) {
                    Ok(values[v.id.0 as usize])
                } else {
                    slot(v.ty, v.span)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut scratch_size = 1;
        for i in f.blocks.iter().flat_map(|b| &b.instructions) {
            if let mir::InstructionKind::AggregateCopy { source, .. } = &i.kind
                && !private_copies.copies.contains_key(&i.id)
                && !private_copies.eliminated_instructions.contains(&i.id)
            {
                scratch_size = scratch_size.max(layout::data(types, source.ty, i.span)?.size);
            }
            let operand = match i.kind {
                mir::InstructionKind::Binary {
                    op: mir::BinaryOp::Equal | mir::BinaryOp::NotEqual,
                    lhs,
                    ..
                } => Some(lhs),
                mir::InstructionKind::MapWrite { key, .. }
                | mir::InstructionKind::MapLookup { key, .. } => Some(key),
                _ => None,
            };
            if let Some(operand) = operand {
                let ty = f.values[operand.0 as usize].ty;
                if layout::aggregate(types, ty) {
                    scratch_size =
                        scratch_size.max(aggregate_values::scratch_bytes(types, ty, i.span)?);
                }
            }
        }
        let scratch = reserve(&mut cursor, scratch_size, f.span)?;
        let ra = reserve(&mut cursor, 4, f.span)?;
        let incoming = (0..abi.arguments.len() + usize::from(abi.hidden.is_some()))
            .map(|_| reserve(&mut cursor, 4, f.span))
            .collect::<Result<Vec<_>, _>>()?;
        let mut calls = BTreeMap::new();
        for i in f.blocks.iter().flat_map(|b| &b.instructions) {
            if let mir::InstructionKind::Call {
                callee, signature, ..
            } = &i.kind
            {
                let a = layout::call_abi(types, callee, signature, i.span)?;
                let mut arguments = vec![];
                for ty in &signature.parameters {
                    arguments.push(if layout::aggregate(types, *ty) {
                        Some(reserve(
                            &mut cursor,
                            layout::data(types, *ty, i.span)?.size,
                            i.span,
                        )?)
                    } else {
                        None
                    });
                }
                let returns = reserve(&mut cursor, a.return_bytes, i.span)?;
                calls.insert(i.id, CallFrame { arguments, returns });
            }
        }
        let temporary_head = (!backing.temporary.is_empty())
            .then(|| reserve(&mut cursor, 4, f.span))
            .transpose()?;
        let size = layout::align(cursor, 4, f.span)?;
        if size.checked_add(abi.stack_bytes).is_none() {
            return Err(error(
                f.span,
                "frame/incoming arguments exceed 32-bit address range",
            ));
        }
        Ok(Self {
            size,
            locals,
            promoted,
            initializer,
            backing,
            temporary_head,
            values,
            edges,
            ra,
            incoming,
            scratch,
            calls,
        })
    }
}
