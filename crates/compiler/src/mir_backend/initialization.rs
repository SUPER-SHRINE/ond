//! Emit the synthetic startup function's constant writes at their original store sites.
use super::{
    emit::Emitter, frame::Frame, globals, layout, memory, mir, private_array_copy::value_uses,
};
use crate::{diagnostic::Diagnostic, source::Span};
use mir::{
    Constant, Instruction, InstructionId, InstructionKind, LocalId, Place, PlaceBase, Projection,
    TypeId, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Plan {
    pub stores: BTreeMap<InstructionId, Store>,
    inlined: BTreeSet<ValueId>,
}

pub(super) struct Store {
    offset: u32,
    value: StoreValue,
}

enum StoreValue {
    Bits(u64),
    String(Vec<u8>),
}

impl Plan {
    pub fn new(
        types: &mir::TypeTable,
        function: &mir::Function,
        promoted: &BTreeSet<LocalId>,
    ) -> Self {
        let mut plan = Self::default();
        let instructions = function.blocks.iter().flat_map(|block| &block.instructions);
        let mut constants = vec![None; function.values.len()];
        for instruction in instructions.clone() {
            if let InstructionKind::Constant(value) = &instruction.kind {
                constants[instruction.results[0].0 as usize] = Some(value);
            }
        }
        let mut uses = value_uses(function);
        for instruction in instructions {
            if let Some(store) =
                Store::for_instruction(types, function, promoted, &constants, instruction)
            {
                plan.stores.insert(instruction.id, store);
                for operand in instruction.kind.operands() {
                    uses[operand.0 as usize] -= 1;
                }
            }
        }
        plan.inlined
            .extend(function.values.iter().filter_map(|value| {
                let index = value.id.0 as usize;
                (uses[index] == 0 && constants[index].is_some()).then_some(value.id)
            }));
        plan
    }

    pub fn inlined(&self, value: ValueId) -> bool {
        self.inlined.contains(&value)
    }
}

impl Store {
    fn for_instruction(
        types: &mir::TypeTable,
        function: &mir::Function,
        promoted: &BTreeSet<LocalId>,
        constants: &[Option<&Constant>],
        instruction: &Instruction,
    ) -> Option<Self> {
        let InstructionKind::Store { place, value, .. } = &instruction.kind else {
            return None;
        };
        let value = match constants[value.0 as usize]? {
            Constant::Integer { bits, .. } | Constant::NumericBits { bits, .. } => {
                StoreValue::Bits(*bits)
            }
            Constant::Float32 { bits, .. } => StoreValue::Bits(u64::from(*bits)),
            Constant::Bool { value, .. } => StoreValue::Bits(u64::from(*value)),
            Constant::StringBytes { bytes, .. } => StoreValue::String(bytes.clone()),
            _ => return None,
        };
        let base_type = match place.base {
            PlaceBase::Static { ty, .. } => ty,
            PlaceBase::Local(id) if promoted.contains(&id) => function.locals[id.0 as usize].ty,
            _ => return None,
        };
        let offset = fixed_offset(types, base_type, constants, place, instruction.span)?;
        Some(Self { offset, value })
    }

    pub fn emit<'a>(
        &self,
        types: &mir::TypeTable,
        frame: &Frame,
        emitter: &mut Emitter,
        place: &'a Place,
        retained_base: &mut Option<&'a PlaceBase>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if *retained_base != Some(&place.base) {
            match &place.base {
                PlaceBase::Static { symbol, .. } => emitter.symbol(2, symbol, span)?,
                PlaceBase::Local(id) => emitter.load(2, frame.local(*id)),
                _ => unreachable!("planned initializer store has a fixed base"),
            }
            *retained_base = Some(&place.base);
        }

        match &self.value {
            StoreValue::Bits(bits) => {
                globals::write_bits(types, place.ty, *bits, self.offset, span, emitter)
            }
            StoreValue::String(bytes) => {
                let word = layout::scalar(types, TypeId::U32, span)?;
                let length = u32::try_from(bytes.len())
                    .map_err(|_| super::error(span, "string literal is too large"))?;
                if bytes.is_empty() {
                    emitter.immediate(1, 0);
                } else {
                    let symbol = emitter.strings.symbol(bytes).to_owned();
                    emitter.symbol(1, &symbol, span)?;
                }
                memory::write(emitter, 1, 2, self.offset, word);
                memory::write(emitter, 0, 2, self.offset + 4, word);
                emitter.immediate(1, length);
                memory::write(emitter, 1, 2, self.offset + 8, word);
                Ok(())
            }
        }
    }
}

fn fixed_offset(
    types: &mir::TypeTable,
    mut ty: TypeId,
    constants: &[Option<&Constant>],
    place: &Place,
    span: Span,
) -> Option<u32> {
    let mut offset = 0u32;
    for projection in &place.projections {
        let (child, relative) = match projection {
            Projection::Field { index, ty: field } => (
                *field,
                *layout::data(types, ty, span)
                    .ok()?
                    .fields
                    .get(*index as usize)?,
            ),
            Projection::Index { index, element } => {
                let mir::TypeKind::Array { length, .. } = types.underlying_kind(ty)? else {
                    return None;
                };
                let Constant::Integer { bits, .. } = constants[index.0 as usize]? else {
                    return None;
                };
                let index = u32::try_from(*bits).ok()?;
                if index >= *length {
                    return None;
                }
                let stride = layout::data(types, *element, span).ok()?.size;
                (*element, index.checked_mul(stride)?)
            }
            _ => return None,
        };
        offset = offset.checked_add(relative)?;
        ty = child;
    }
    Some(offset)
}
