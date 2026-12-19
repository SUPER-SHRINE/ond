//! Direct Kagura lowering for fixed-point operations with cheap exact forms.
use super::{emit::Emitter, function::Context, *};

#[derive(Debug, Clone)]
pub(super) struct Constants(Vec<(mir::ValueId, u64)>);

impl Constants {
    pub(super) fn new(types: &mir::TypeTable, function: &mir::Function) -> Self {
        let mut values = Vec::new();
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            let Some(&result) = instruction.results.first() else {
                continue;
            };
            let bits = match &instruction.kind {
                mir::InstructionKind::Constant(mir::Constant::Zero(ty))
                    if types.fixed_fraction(*ty).is_some() =>
                {
                    0
                }
                mir::InstructionKind::Constant(
                    mir::Constant::Integer { bits, ty } | mir::Constant::NumericBits { bits, ty },
                ) if types.fixed_fraction(*ty).is_some() => *bits,
                _ => continue,
            };
            values.push((result, bits));
        }
        values.sort_unstable_by_key(|(value, _)| *value);
        Self(values)
    }

    pub(super) fn get(&self, value: mir::ValueId) -> Option<u64> {
        self.0
            .binary_search_by_key(&value, |(id, _)| *id)
            .ok()
            .map(|index| self.0[index].1)
    }
}

pub(super) fn negate_loaded(e: &mut Emitter, fraction: u32, span: Span) {
    if fraction == 16 {
        e.immediate(2, 0x8000_0000);
        e.emit(13, 3, 1, 2, 0);
        e.trap_if_nonzero(3);
        e.emit(1, 1, 1, 1, 0);
        e.emit(0, 1, 1, 0, 1);
        return;
    }
    let safe = e.label();
    e.emit(13, 3, 1, 0, 0);
    e.near_branch(3, safe, span);
    e.immediate(4, 0x8000_0000);
    e.emit(13, 3, 2, 4, 0);
    e.trap_if_nonzero(3);
    e.bind(safe);
    wide::negate(e);
}

pub(super) fn lower_cast(cx: &mut Context<'_>, value: mir::ValueId, to: mir::TypeId) -> bool {
    let from = cx.ty(value);
    let from_fraction = cx.p.types.fixed_fraction(from);
    let to_fraction = cx.p.types.fixed_fraction(to);
    let from_kind = cx.p.types.underlying_id(from);
    let to_kind = cx.p.types.underlying_id(to);

    if let (Some(fraction @ (16 | 32)), None, Some(mir::TypeId::I32 | mir::TypeId::U32)) =
        (from_fraction, to_fraction, to_kind)
    {
        cx.load_first(value, if fraction == 16 { 1 } else { 2 });
        let e = &mut *cx.e;
        if fraction == 16 {
            e.emit(2, 2, 1, 0, 0xc01f_u16 as i16);
            e.emit(2, 2, 2, 0, 0x8010_u16 as i16);
            e.emit(0, 1, 1, 2, 0);
            e.emit(2, 1, 1, 0, 0xc010_u16 as i16);
            if to_kind == Some(mir::TypeId::U32) {
                e.emit(2, 3, 1, 0, 0xc01f_u16 as i16);
                e.trap_if_nonzero(3);
            }
        } else {
            e.emit(2, 3, 2, 0, 0x801f_u16 as i16);
            e.emit(13, 4, 1, 0, 4);
            e.emit(3, 5, 3, 4, 0);
            e.emit(0, 2, 2, 5, 0);
            if to_kind == Some(mir::TypeId::U32) {
                e.emit(2, 3, 2, 0, 0xc01f_u16 as i16);
                e.trap_if_nonzero(3);
            }
            e.emit(0, 1, 2, 0, 0);
        }
        return true;
    }

    if from_fraction == Some(16) && to_fraction == Some(32) {
        cx.load_first(value, 1);
        let e = &mut *cx.e;
        e.emit(0, 3, 1, 0, 0);
        e.emit(2, 1, 1, 0, 16);
        e.emit(2, 2, 3, 0, 0xc010_u16 as i16);
        return true;
    }

    if from_fraction == Some(32) && to_fraction == Some(16) {
        cx.load_first(value, 2);
        let e = &mut *cx.e;
        e.emit(0, 12, 1, 0, 0);
        e.emit(2, 3, 1, 0, 0x8010_u16 as i16);
        e.emit(2, 4, 2, 0, 16);
        or(e, 1, 3, 4, 5);
        e.emit(2, 2, 2, 0, 0xc010_u16 as i16);
        round_shift64(e, 12, 1, 2, 16);
        e.emit(2, 3, 1, 0, 0xc01f_u16 as i16);
        e.emit(13, 4, 2, 3, 4);
        e.trap_if_nonzero(4);
        return true;
    }

    if from_fraction.is_none()
        && matches!(from_kind, Some(mir::TypeId::I32 | mir::TypeId::U32))
        && matches!(to_fraction, Some(16 | 32))
    {
        cx.load_first(value, 1);
        let e = &mut *cx.e;
        if to_fraction == Some(16) {
            if from_kind == Some(mir::TypeId::I32) {
                e.emit(0, 2, 1, 0, 0);
                e.emit(2, 1, 1, 0, 16);
                e.emit(2, 3, 1, 0, 0xc010_u16 as i16);
                e.emit(13, 4, 3, 2, 4);
                e.trap_if_nonzero(4);
            } else {
                e.emit(2, 2, 1, 0, 0x800f_u16 as i16);
                e.trap_if_nonzero(2);
                e.emit(2, 1, 1, 0, 16);
            }
        } else {
            if from_kind == Some(mir::TypeId::U32) {
                e.emit(2, 3, 1, 0, 0x801f_u16 as i16);
                e.trap_if_nonzero(3);
            }
            e.emit(0, 2, 1, 0, 0);
            e.emit(0, 1, 0, 0, 0);
        }
        return true;
    }

    false
}

pub(super) fn lower_binary(
    cx: &mut Context<'_>,
    op: mir::BinaryOp,
    lhs: mir::ValueId,
    rhs: mir::ValueId,
    fraction: u32,
    span: Span,
) -> bool {
    match op {
        mir::BinaryOp::Add | mir::BinaryOp::Subtract if fraction == 16 => {
            lower_add_sub16(cx, op, lhs, rhs, span);
            true
        }
        mir::BinaryOp::Add | mir::BinaryOp::Subtract if fraction == 32 => {
            lower_add_sub32(cx, op, lhs, rhs, span);
            true
        }
        mir::BinaryOp::Multiply if fraction == 16 => {
            let lhs_constant = cx.fixed_constants.get(lhs).and_then(integer_factor);
            let rhs_constant = cx.fixed_constants.get(rhs).and_then(integer_factor);
            if let Some(factor) = rhs_constant {
                lower_multiply16_integer(cx, lhs, factor);
                return true;
            }
            if let Some(factor) = lhs_constant {
                lower_multiply16_integer(cx, rhs, factor);
                return true;
            }
            lower_multiply16(cx, lhs, rhs);
            true
        }
        mir::BinaryOp::Divide | mir::BinaryOp::Remainder => {
            let Some(divisor) = cx.fixed_constants.get(rhs) else {
                return false;
            };
            let sign_bit = 1u64 << (fraction * 2 - 1);
            if divisor == 0 || divisor & sign_bit != 0 || divisor.count_ones() != 1 {
                return false;
            }
            let shift = divisor.trailing_zeros();
            if op == mir::BinaryOp::Remainder {
                match fraction {
                    16 => lower_remainder16(cx, lhs, shift, span),
                    32 => lower_remainder32(cx, lhs, shift, span),
                    _ => return false,
                }
                return true;
            }
            if shift < fraction {
                return false;
            }
            match fraction {
                16 => lower_divide16(cx, lhs, shift - fraction),
                32 => lower_divide32(cx, lhs, shift - fraction),
                _ => return false,
            }
            true
        }
        _ => false,
    }
}

fn integer_factor(bits: u64) -> Option<i32> {
    let raw = bits as u32 as i32;
    (raw & 0xffff == 0).then_some(raw >> 16)
}

fn lower_multiply16_integer(cx: &mut Context<'_>, value: mir::ValueId, factor: i32) {
    if factor == 0 {
        cx.e.emit(0, 1, 0, 0, 0);
        return;
    }
    cx.load_first(value, 1);
    let e = &mut *cx.e;
    if factor == 1 {
        return;
    }
    if factor > 1 && (factor as u32).is_power_of_two() {
        let shift = (factor as u32).trailing_zeros();
        e.emit(0, 2, 1, 0, 0);
        e.emit(2, 1, 1, 0, shift as i16);
        e.emit(2, 3, 1, 0, (0xc000_u16 | shift as u16) as i16);
        e.emit(13, 4, 3, 2, 4);
        e.trap_if_nonzero(4);
        return;
    }

    let (low_bound, high_bound) = if factor > 0 {
        (i32::MIN, i32::MAX)
    } else {
        (i32::MAX, i32::MIN)
    };
    let low = i64::from(low_bound) / i64::from(factor);
    let high = i64::from(high_bound) / i64::from(factor);
    if low > i64::from(i32::MIN) {
        e.immediate(2, low as u32);
        e.emit(13, 3, 1, 2, 1);
        e.trap_if_nonzero(3);
    }
    if high < i64::from(i32::MAX) {
        e.immediate(2, high as u32);
        e.emit(13, 3, 2, 1, 1);
        e.trap_if_nonzero(3);
    }
    e.immediate(2, factor as u32);
    e.emit(3, 1, 1, 2, 0);
}

fn lower_add_sub16(
    cx: &mut Context<'_>,
    op: mir::BinaryOp,
    lhs: mir::ValueId,
    rhs: mir::ValueId,
    span: Span,
) {
    cx.load_first(lhs, 1);
    cx.load(rhs, 2);
    let e = &mut *cx.e;
    e.emit(2, 12, 1, 0, 0xc01f_u16 as i16);
    e.emit(2, 13, 2, 0, 0xc01f_u16 as i16);
    if op == mir::BinaryOp::Add {
        e.emit(0, 1, 1, 2, 0);
    } else {
        e.emit(1, 2, 2, 2, 0);
        e.emit(0, 2, 2, 0, 1);
        e.emit(0, 1, 1, 2, 0);
    }
    let done = e.label();
    let result_sign = 5;
    let guard = 6;
    let sign_mode = if op == mir::BinaryOp::Add { 0 } else { 4 };
    e.emit(13, guard, 12, 13, sign_mode);
    e.near_branch(guard, done, span);
    e.emit(2, result_sign, 1, 0, 0xc01f_u16 as i16);
    e.emit(13, guard, result_sign, 12, 4);
    e.trap_if_nonzero(guard);
    e.bind(done);
}

fn lower_add_sub32(
    cx: &mut Context<'_>,
    op: mir::BinaryOp,
    lhs: mir::ValueId,
    rhs: mir::ValueId,
    span: Span,
) {
    cx.load_first(lhs, 2);
    cx.load(rhs, 3);
    cx.load_word(rhs, 1, 4);
    let e = &mut *cx.e;
    e.emit(2, 12, 2, 0, 0xc01f_u16 as i16);
    e.emit(2, 13, 4, 0, 0xc01f_u16 as i16);
    if op == mir::BinaryOp::Add {
        wide::add(e);
    } else {
        wide::subtract(e);
    }
    let done = e.label();
    let result_sign = 5;
    let guard = 6;
    let sign_mode = if op == mir::BinaryOp::Add { 0 } else { 4 };
    e.emit(13, guard, 12, 13, sign_mode);
    e.near_branch(guard, done, span);
    e.emit(2, result_sign, 2, 0, 0xc01f_u16 as i16);
    e.emit(13, guard, result_sign, 12, 4);
    e.trap_if_nonzero(guard);
    e.bind(done);
}

fn lower_multiply16(cx: &mut Context<'_>, lhs: mir::ValueId, rhs: mir::ValueId) {
    cx.load_first(lhs, 1);
    cx.load(rhs, 2);
    let e = &mut *cx.e;
    e.emit(2, 3, 1, 0, 0xc010_u16 as i16);
    e.emit(2, 4, 2, 0, 0xc010_u16 as i16);
    e.emit(2, 1, 1, 0, 16);
    e.emit(2, 1, 1, 0, 0x8010_u16 as i16);
    e.emit(2, 2, 2, 0, 16);
    e.emit(2, 2, 2, 0, 0x8010_u16 as i16);

    e.emit(3, 6, 3, 4, 0);
    e.emit(3, 5, 1, 2, 0);
    e.emit(2, 13, 5, 0, 16);
    e.emit(2, 13, 13, 0, 0x8010_u16 as i16);
    e.emit(2, 12, 5, 0, 0x8010_u16 as i16);

    // With x,y in [0,65535] and signed A,B, p=x*y, t=A*y+(p>>16),
    // and u=B*x+(t&65535) preserve the exact product quotient and remainder.
    e.emit(3, 5, 3, 2, 0);
    e.emit(0, 5, 5, 12, 0);
    e.emit(2, 12, 5, 0, 0xc010_u16 as i16);
    e.emit(3, 2, 4, 1, 0);
    e.emit(2, 4, 5, 0, 16);
    e.emit(2, 4, 4, 0, 0x8010_u16 as i16);
    e.emit(0, 2, 2, 4, 0);

    // Round floor(product / 2^16) to nearest, ties to even. Its parity is u&1.
    e.emit(2, 4, 2, 0, 31);
    e.emit(2, 4, 4, 0, 0x801f_u16 as i16);
    e.immediate(5, 0x7fff);
    e.emit(0, 5, 13, 5, 0);
    e.emit(0, 5, 5, 4, 0);
    e.emit(2, 5, 5, 0, 0x8010_u16 as i16);
    e.emit(0, 2, 2, 5, 0);

    // high=A*B+(t>>16)+(u>>16); low=(u&65535). Their pair is the
    // rounded raw q16 value, whose upper half must sign-extend into high.
    e.emit(2, 5, 2, 0, 0xc010_u16 as i16);
    e.emit(0, 5, 5, 12, 0);
    e.emit(0, 5, 5, 6, 0);
    e.emit(2, 4, 2, 0, 16);
    e.emit(2, 4, 4, 0, 0x8010_u16 as i16);
    e.emit(2, 1, 5, 0, 16);
    e.emit(0, 1, 1, 4, 0);

    e.emit(2, 3, 1, 0, 0xc010_u16 as i16);
    e.emit(13, 4, 5, 3, 4);
    e.trap_if_nonzero(4);
}

fn lower_remainder16(cx: &mut Context<'_>, lhs: mir::ValueId, shift: u32, span: Span) {
    cx.load_first(lhs, 1);
    let e = &mut *cx.e;
    if shift == 0 {
        e.emit(0, 1, 0, 0, 0);
        return;
    }
    e.emit(0, 3, 1, 0, 0);
    let mask = (1u32 << shift) - 1;
    e.immediate(2, mask);
    and(e, 1, 1, 2);
    let done = e.label();
    e.emit(13, 4, 3, 0, 1);
    e.near_branch(4, done, span);
    e.near_branch(1, done, span);
    e.immediate(2, 1u32 << shift);
    subtract32(e, 1, 1, 2);
    e.bind(done);
}

fn lower_remainder32(cx: &mut Context<'_>, lhs: mir::ValueId, shift: u32, span: Span) {
    cx.load_first(lhs, 2);
    let e = &mut *cx.e;
    if shift == 0 {
        e.emit(0, 1, 0, 0, 0);
        e.emit(0, 2, 0, 0, 0);
        return;
    }
    e.emit(0, 13, 2, 0, 0);
    match shift {
        1..=31 => {
            e.immediate(4, (1u32 << shift) - 1);
            and(e, 1, 1, 4);
            e.emit(0, 2, 0, 0, 0);
        }
        32 => {
            e.emit(0, 2, 0, 0, 0);
        }
        33..=63 => {
            e.immediate(4, (1u32 << (shift - 32)) - 1);
            and(e, 2, 2, 4);
        }
        _ => unreachable!(),
    }
    let done = e.label();
    e.emit(2, 3, 13, 0, 0xc01f_u16 as i16);
    e.emit(13, 3, 3, 0, 1);
    e.near_branch(3, done, span);
    or(e, 3, 1, 2, 4);
    e.near_branch(3, done, span);
    if shift < 32 {
        e.immediate(4, 1u32 << shift);
        subtract32(e, 1, 1, 4);
        e.immediate(2, u32::MAX);
    } else if shift == 32 {
        e.immediate(2, u32::MAX);
    } else {
        e.immediate(4, 1u32 << (shift - 32));
        subtract32(e, 2, 2, 4);
    }
    e.bind(done);
}

fn lower_divide16(cx: &mut Context<'_>, lhs: mir::ValueId, shift: u32) {
    cx.load_first(lhs, 1);
    let e = &mut *cx.e;
    if shift == 0 {
        return;
    }
    let original = 3;
    e.emit(0, original, 1, 0, 0);
    e.emit(2, 1, 1, 0, (0xc000_u16 | shift as u16) as i16);
    round_shift32(e, original, 1, shift, 4);
}

fn lower_divide32(cx: &mut Context<'_>, lhs: mir::ValueId, shift: u32) {
    cx.load_first(lhs, 2);
    let e = &mut *cx.e;
    if shift == 0 {
        return;
    }
    let original_low = 12;
    let original_high = 13;
    e.emit(0, original_low, 1, 0, 0);
    e.emit(0, original_high, 2, 0, 0);
    e.emit(2, 3, original_low, 0, (0x8000_u16 | shift as u16) as i16);
    e.emit(2, 4, original_high, 0, (32 - shift) as i16);
    or(e, 1, 3, 4, 5);
    e.emit(2, 2, original_high, 0, (0xc000_u16 | shift as u16) as i16);
    round_shift64(e, original_low, 1, 2, shift);
}

fn round_shift32(e: &mut Emitter, original: u8, result: u8, shift: u32, scratch: u8) {
    let mask = (1u32 << shift) - 1;
    e.immediate(scratch, mask);
    and(e, scratch, original, scratch);
    round_shift_low(e, scratch, result, None, shift, 6);
}

fn round_shift64(e: &mut Emitter, original_low: u8, result_low: u8, result_high: u8, shift: u32) {
    let mask = (1u32 << shift) - 1;
    e.immediate(4, mask);
    and(e, 5, original_low, 4);
    round_shift_low(e, 5, result_low, Some(result_high), shift, 6);
}

fn round_shift_low(
    e: &mut Emitter,
    remainder: u8,
    result_low: u8,
    result_high: Option<u8>,
    shift: u32,
    scratch: u8,
) {
    let half_minus_one = (1u32 << (shift - 1)) - 1;
    e.immediate(3, half_minus_one);
    e.emit(0, scratch, remainder, 3, 0);
    e.emit(2, 4, result_low, 0, 31);
    e.emit(2, 4, 4, 0, 0x801f_u16 as i16);
    e.emit(0, scratch, scratch, 4, 0);
    e.emit(2, scratch, scratch, 0, (0x8000_u16 | shift as u16) as i16);
    if let Some(high) = result_high {
        e.emit(0, 5, result_low, 0, 0);
        e.emit(0, result_low, result_low, scratch, 0);
        e.emit(13, scratch, result_low, 5, 2);
        e.emit(0, high, high, scratch, 0);
    } else {
        e.emit(0, result_low, result_low, scratch, 0);
    }
}

fn and(e: &mut Emitter, dest: u8, left: u8, right: u8) {
    e.emit(1, dest, left, right, 0);
    e.emit(1, dest, dest, dest, 0);
}

fn or(e: &mut Emitter, dest: u8, left: u8, right: u8, scratch: u8) {
    e.emit(1, scratch, left, left, 0);
    e.emit(1, dest, right, right, 0);
    e.emit(1, dest, dest, scratch, 0);
}

fn subtract32(e: &mut Emitter, dest: u8, left: u8, right: u8) {
    e.emit(1, right, right, right, 0);
    e.emit(0, right, right, 0, 1);
    e.emit(0, dest, left, right, 0);
}
