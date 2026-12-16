//! Typed aggregate equality, map-key hashing and map-key storage.
use super::{emit::Emitter, function::Context, maps, memory, *};
use mir::{TypeId, TypeKind, TypeTable, ValueId};

const STATE_BYTES: u32 = 4;
const LEVEL_BYTES: u32 = 12;
const HASH_OFFSET_BASIS: u32 = 2166136261;
const HASH_PRIME: u32 = 16777619;

pub(super) fn scratch_bytes(types: &TypeTable, ty: TypeId, span: Span) -> Result<u32, Diagnostic> {
    fn depth(
        types: &TypeTable,
        ty: TypeId,
        depths: &mut std::collections::BTreeMap<TypeId, u32>,
    ) -> u32 {
        if let Some(&depth) = depths.get(&ty) {
            return depth;
        }
        let depth = match types.underlying_kind(ty) {
            Some(TypeKind::Array { element, .. }) => 1 + depth(types, *element, depths),
            Some(TypeKind::Struct(shape)) => {
                1 + shape
                    .fields
                    .iter()
                    .map(|field| depth(types, field.ty, depths))
                    .max()
                    .unwrap_or(0)
            }
            _ => 0,
        };
        depths.insert(ty, depth);
        depth
    }
    depth(types, ty, &mut std::collections::BTreeMap::new())
        .checked_mul(LEVEL_BYTES)
        .and_then(|bytes| bytes.checked_add(STATE_BYTES))
        .ok_or_else(|| error(span, "aggregate operation scratch overflow"))
}

impl Context<'_> {
    pub(super) fn aggregate_equal(
        &mut self,
        lhs: ValueId,
        rhs: ValueId,
        equal: bool,
        span: Span,
    ) -> Result<(), Diagnostic> {
        memory::address(self.e, 4, self.frame.value(lhs));
        memory::address(self.e, 5, self.frame.value(rhs));
        let different = self.e.label();
        let done = self.e.label();
        self.walk_aggregate(self.ty(lhs), span, LeafOperation::Equal { different })?;
        self.e.immediate(1, u32::from(equal));
        self.e.near_branch(0, done, span);
        self.e.bind(different);
        self.e.immediate(1, u32::from(!equal));
        self.e.bind(done);
        Ok(())
    }

    pub(super) fn aggregate_key_equal(
        &mut self,
        ty: TypeId,
        span: Span,
        different: usize,
        matched: usize,
    ) -> Result<(), Diagnostic> {
        // An expandable branch can use r12. Keep the bucket link alive on
        // both exits; r6 (the entry address) is untouched by the walker.
        self.e.store(12, self.frame.scratch);
        let mismatch = self.e.label();
        let restore = self.e.label();
        self.walk_aggregate(
            ty,
            span,
            LeafOperation::Equal {
                different: mismatch,
            },
        )?;
        self.e.immediate(1, 0);
        self.e.near_branch(0, restore, span);
        self.e.bind(mismatch);
        self.e.immediate(1, 1);
        self.e.bind(restore);
        self.e.load(12, self.frame.scratch);
        self.e.near_branch(1, matched, span);
        self.e.near_branch(0, different, span);
        Ok(())
    }

    pub(super) fn hash_aggregate_key(&mut self, ty: TypeId, span: Span) -> Result<(), Diagnostic> {
        self.e.immediate(5, 0);
        self.e.immediate(1, HASH_OFFSET_BASIS);
        self.e.store(1, self.frame.scratch);
        self.walk_aggregate(ty, span, LeafOperation::Hash(self.frame.scratch))?;
        self.e.load(1, self.frame.scratch);
        Ok(())
    }

    pub(super) fn copy_aggregate_key(&mut self, ty: TypeId, span: Span) -> Result<(), Diagnostic> {
        self.walk_aggregate(ty, span, LeafOperation::Copy)
    }

    // r4/r5 enter with leaf addresses. Each enclosing aggregate keeps its
    // own addresses (and, for an array, a countdown) in reusable frame scratch.
    fn walk_aggregate(
        &mut self,
        ty: TypeId,
        span: Span,
        operation: LeafOperation,
    ) -> Result<(), Diagnostic> {
        let types = &self.p.types;
        let slot = self.frame.scratch + STATE_BYTES;
        if layout::data(types, ty, span)?.size != 0 {
            walk(self.e, types, ty, slot, span, operation)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum LeafOperation {
    Equal { different: usize },
    Hash(u32),
    Copy,
}

fn walk(
    e: &mut Emitter,
    types: &TypeTable,
    ty: TypeId,
    slot: u32,
    span: Span,
    operation: LeafOperation,
) -> Result<(), Diagnostic> {
    match types.underlying_kind(ty) {
        Some(TypeKind::Array { element, length }) => {
            let stride = layout::data(types, *element, span)?.size;
            if *length == 0 || stride == 0 {
                return Ok(());
            }
            e.store(4, slot);
            e.store(5, slot + 4);
            e.immediate(1, *length);
            e.store(1, slot + 8);
            let body = e.label();
            let done = e.label();
            e.bind(body);
            e.load(4, slot);
            e.load(5, slot + 4);
            walk(e, types, *element, slot + LEVEL_BYTES, span, operation)?;
            e.load(1, slot + 8);
            e.emit(0, 1, 1, 0, -1);
            e.near_branch(1, done, span);
            e.store(1, slot + 8);
            e.immediate(1, stride);
            for (reg, offset) in [(4, slot), (5, slot + 4)] {
                e.load(reg, offset);
                e.emit(0, reg, reg, 1, 0);
                e.store(reg, offset);
            }
            e.branch(0, body, span);
            e.bind(done);
        }
        Some(TypeKind::Struct(shape)) => {
            let data = layout::data(types, ty, span)?;
            e.store(4, slot);
            e.store(5, slot + 4);
            for (field, at) in shape.fields.iter().zip(data.fields) {
                for (reg, offset) in [(4, slot), (5, slot + 4)] {
                    e.load(reg, offset);
                    if at != 0 {
                        e.immediate(1, at);
                        e.emit(0, reg, reg, 1, 0);
                    }
                }
                walk(e, types, field.ty, slot + LEVEL_BYTES, span, operation)?;
            }
        }
        _ => match operation {
            LeafOperation::Equal { different } => {
                let matched = e.label();
                let mismatch = e.label();
                maps::equal_leaf(e, types, ty, span, mismatch, matched)?;
                e.bind(mismatch);
                e.branch(0, different, span);
                e.bind(matched);
            }
            LeafOperation::Hash(state) => {
                maps::hash_leaf(e, types, ty, span)?;
                e.load(2, state);
                maps::xor(e, 1, 2, 3);
                e.immediate(2, HASH_PRIME);
                e.emit(3, 1, 1, 2, 0);
                e.store(1, state);
            }
            LeafOperation::Copy => memory::copy(e, types, ty, span)?,
        },
    }
    Ok(())
}
