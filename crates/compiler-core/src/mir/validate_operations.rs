//! Operation-specific contracts and resolved function symbols.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn cast_valid(types: &TypeTable, from: TypeId, to: TypeId) -> bool {
    if types.is_raw_pointer(from) || types.is_raw_pointer(to) {
        return types.allows_raw_pointer_cast(from, to);
    }
    let numeric = |ty| types.is_numeric(ty);
    (types.underlying_id(from).is_some() && types.underlying_id(from) == types.underlying_id(to))
        || (numeric(from) && numeric(to))
}

pub(super) fn function(types: &TypeTable, f: &Function) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let mut error = |block, message: &str| {
        errors.push(ValidationError {
            function: f.name.clone(),
            block,
            message: message.into(),
        })
    };
    let parameter_set = f.parameters.iter().copied().collect::<BTreeSet<_>>();
    if parameter_set.len() != f.parameters.len()
        || f.locals
            .iter()
            .filter(|l| l.kind == LocalKind::Parameter)
            .any(|l| !parameter_set.contains(&l.id))
    {
        error(
            None,
            "parameter locals are duplicated or missing from the signature",
        );
    }
    let ty = |id: ValueId| f.values.get(id.0 as usize).map(|v| v.ty);
    let nil_values = f
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::Constant(Constant::Nil(_)) => instruction.results.first().copied(),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    if f.blocks
        .get(f.entry.0 as usize)
        .is_some_and(|b| !b.parameters.is_empty())
    {
        error(Some(f.entry), "entry block must not have block parameters");
    }
    for block in &f.blocks {
        for i in &block.instructions {
            let result = i.results.first().and_then(|value| ty(*value));
            let element = |id| match types.underlying_kind(id) {
                Some(TypeKind::Slice(element)) => Some(*element),
                _ => None,
            };
            let map_types = |id| match types.underlying_kind(id) {
                Some(TypeKind::Map { key, value }) => Some((*key, *value)),
                _ => None,
            };
            let is_string = |id| matches!(types.underlying_kind(id), Some(TypeKind::String));
            let u32_value = |value| ty(value) == Some(TypeId::U32);
            let valid = match &i.kind {
                InstructionKind::Constant(c) => match c {
                    Constant::Zero(_) => true,
                    Constant::Integer { bits, ty } => crate::constant::integer_range(types, *ty)
                        .is_some_and(|(min, max)| {
                            let value = if min < 0 {
                                *bits as i64 as i128
                            } else {
                                i128::from(*bits)
                            };
                            value >= min && value <= max
                        }),
                    Constant::Float32 { ty, .. } => {
                        matches!(types.underlying_kind(*ty), Some(TypeKind::F32))
                    }
                    Constant::NumericBits { bits, ty } => match types.underlying_kind(*ty) {
                        Some(TypeKind::F64 | TypeKind::Q32) => true,
                        Some(TypeKind::Q16) => u32::try_from(*bits).is_ok(),
                        _ => false,
                    },
                    Constant::Bool { ty, .. } => {
                        matches!(types.underlying_kind(*ty), Some(TypeKind::Bool))
                    }
                    Constant::StringBytes { bytes, ty } => is_string(*ty) && u32::try_from(bytes.len()).is_ok(),
                    Constant::Nil(ty) => matches!(
                        types.underlying_kind(*ty),
                        Some(TypeKind::Pointer(_) | TypeKind::Function(_) | TypeKind::Interface(_) | TypeKind::Map { .. })
                    ),
                    Constant::Function { ty, signature, .. } => {
                        matches!(types.underlying_kind(*ty), Some(TypeKind::Function(actual)) if actual == signature)
                    }
                },
                InstructionKind::Unary { op, operand } => ty(*operand).is_some_and(|ty| match op {
                    UnaryOp::Negate => types.is_integer(ty) || types.is_float(ty),
                    UnaryOp::FixedNegate => types.fixed_fraction(ty).is_some(),
                    UnaryOp::FloatPlus => types.is_float(ty),
                    UnaryOp::BitNot => types.is_integer(ty) || types.fixed_fraction(ty).is_some(),
                    UnaryOp::LogicalNot => {
                        matches!(types.underlying_kind(ty), Some(TypeKind::Bool))
                    }
                }),
                InstructionKind::PackClosure { environment, .. } => {
                    matches!(ty(*environment).and_then(|ty| types.kind(ty)), Some(TypeKind::Pointer(_)))
                        && matches!(result.and_then(|ty| types.underlying_kind(ty)), Some(TypeKind::Function(_)))
                }
                InstructionKind::CaptureEnvironment { base } => {
                    u32_value(*base)
                        && matches!(result.and_then(|ty| types.kind(ty)), Some(TypeKind::Pointer(_)))
                }
                InstructionKind::Binary { op, lhs, rhs, overflow } => ty(*lhs).is_some_and(|ty| match op {
                    BinaryOp::FloatAdd
                    | BinaryOp::FloatSubtract
                    | BinaryOp::FloatMultiply
                    | BinaryOp::FloatDivide
                    | BinaryOp::FloatEqual
                    | BinaryOp::FloatNotEqual
                    | BinaryOp::FloatLess
                    | BinaryOp::FloatLessEqual
                    | BinaryOp::FloatGreater
                    | BinaryOp::FloatGreaterEqual => types.is_float(ty),
                    BinaryOp::Equal | BinaryOp::NotEqual => {
                        types.is_integer(ty)
                            || types.fixed_fraction(ty).is_some()
                            || matches!(
                                types.underlying_kind(ty),
                                Some(TypeKind::Bool | TypeKind::Pointer(_) | TypeKind::Interface(_))
                            )
                            || (matches!(types.underlying_kind(ty), Some(TypeKind::Array { .. } | TypeKind::Struct(_)))
                                && types.supports_value_equality(ty))
                            || (matches!(types.underlying_kind(ty), Some(TypeKind::Function(_) | TypeKind::Map { .. }))
                                && (nil_values.contains(lhs) || nil_values.contains(rhs)))
                    }
                    BinaryOp::LessSigned
                    | BinaryOp::LessEqualSigned
                    | BinaryOp::GreaterSigned
                    | BinaryOp::GreaterEqualSigned => {
                        types.is_signed_integer(ty) || types.fixed_fraction(ty).is_some()
                    }
                    BinaryOp::ShiftRightArithmetic => types.is_signed_integer(ty)
                        || (types.fixed_fraction(ty).is_some() && *overflow == OverflowBehavior::Wrap),
                    BinaryOp::LessUnsigned
                    | BinaryOp::LessEqualUnsigned
                    | BinaryOp::GreaterUnsigned
                    | BinaryOp::GreaterEqualUnsigned
                    | BinaryOp::ShiftRightLogical => {
                        types.is_integer(ty) && !types.is_signed_integer(ty)
                    }
                    BinaryOp::Add
                    | BinaryOp::Subtract
                    | BinaryOp::Multiply
                    | BinaryOp::Divide
                    | BinaryOp::Remainder => {
                        types.is_integer(ty) || types.fixed_fraction(ty).is_some()
                    }
                    BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::BitAndNot
                    | BinaryOp::ShiftLeft => types.is_integer(ty)
                        || (types.fixed_fraction(ty).is_some() && *overflow == OverflowBehavior::Wrap),
                }),
                InstructionKind::Cast {
                    value,
                    to,
                    behavior,
                } => ty(*value).is_some_and(|from| {
                    if *behavior == CastBehavior::ReinterpretBits {
                        types.allows_fixed_bit_cast(from, *to)
                    } else {
                        cast_valid(types, from, *to)
                        && (cast_behavior(types, from, *to) != CastBehavior::Checked
                            || *behavior == CastBehavior::Checked)
                    }
                }),
                InstructionKind::BufferAlloc { size } => {
                    u32_value(*size) && result == Some(TypeId::BUFFER)
                }
                InstructionKind::BufferFree { handle } => ty(*handle) == Some(TypeId::BUFFER),
                InstructionKind::BufferLen { handle } => {
                    ty(*handle).and_then(|ty| types.underlying_id(ty)) == Some(TypeId::BUFFER)
                        && result == Some(TypeId::U32)
                }
                InstructionKind::BufferRaw { handle } => {
                    ty(*handle).and_then(|ty| types.underlying_id(ty)) == Some(TypeId::BUFFER)
                        && matches!(result.and_then(|ty| types.kind(ty)), Some(TypeKind::RawPointer(TypeId::U8)))
                }
                InstructionKind::MapMake { hint } => {
                    result.and_then(map_types).is_some() && hint.is_none_or(u32_value)
                }
                InstructionKind::MapLen { map } => {
                    ty(*map).and_then(map_types).is_some() && result == Some(TypeId::U32)
                }
                InstructionKind::MapNext { map, bucket, previous } => {
                    ty(*map).and_then(map_types).is_some_and(|(key, value)| {
                        u32_value(*bucket) && ty(*previous) == ty(*map)
                            && i.results.iter().map(|id| ty(*id)).eq([
                                Some(TypeId::U32), ty(*map), Some(key), Some(value), Some(TypeId::BOOL),
                            ])
                    })
                }
                InstructionKind::MapLookup { map, key } => {
                    ty(*map).and_then(map_types).is_some_and(|(k, v)| {
                        ty(*key) == Some(k) && result == Some(v)
                            && i.results.get(1).is_none_or(|ok| ty(*ok) == Some(TypeId::BOOL))
                    })
                }
                InstructionKind::MapWrite { map, key, value } => {
                    ty(*map).and_then(map_types).is_some_and(|(k, v)| {
                        ty(*key) == Some(k) && value.is_none_or(|value| ty(value) == Some(v))
                    })
                }
                InstructionKind::SliceMake { length, capacity } => {
                    result.and_then(element).is_some() && u32_value(*length) && u32_value(*capacity)
                }
                InstructionKind::SliceAppend { slice, values, spread } => {
                    ty(*slice) == result && result.and_then(element).is_some_and(|item| {
                        if *spread {
                            matches!(values.as_slice(), [value] if ty(*value).and_then(element) == Some(item))
                        } else {
                            !values.is_empty() && values.iter().all(|v| ty(*v) == Some(item))
                        }
                    })
                }
                InstructionKind::SliceRange { slice, lo, hi } => {
                    ty(*slice) == result && result.is_some_and(|ty| is_string(ty) || element(ty).is_some())
                        && u32_value(*lo) && u32_value(*hi)
                }
                InstructionKind::SliceMeasure { slice, capacity } => {
                    ty(*slice).is_some_and(|ty| element(ty).is_some() || !capacity && is_string(ty))
                        && result == Some(TypeId::U32)
                }
                InstructionKind::StringIndex { base, index } => {
                    ty(*base).is_some_and(is_string) && u32_value(*index)
                        && result == Some(TypeId::U8)
                }
                InstructionKind::Here { path, line } => {
                    ty(*path) == Some(TypeId::STRING) && result == Some(TypeId::STRING) && *line != 0
                }
                InstructionKind::StringConcat { lhs, rhs } => {
                    ty(*lhs) == ty(*rhs) && ty(*lhs) == result && result.is_some_and(is_string)
                }
                InstructionKind::StringEqual { lhs, rhs } => {
                    ty(*lhs) == ty(*rhs) && ty(*lhs).is_some_and(is_string)
                        && result == Some(TypeId::BOOL)
                }
                InstructionKind::StringConvert { value } => {
                    ty(*value).zip(result).is_some_and(|(from, to)| {
                        (is_string(from) && element(to) == Some(TypeId::U8))
                            || (element(from) == Some(TypeId::U8) && is_string(to))
                    })
                }
                InstructionKind::InterfacePack { value, by_reference, keys, table } => {
                    let pointer = ty(*value).is_some_and(|ty| matches!(types.underlying_kind(ty), Some(TypeKind::Pointer(_))));
                    pointer == *by_reference && !table.is_empty()
                        && matches!(result.and_then(|ty| types.underlying_kind(ty)),
                            Some(TypeKind::Interface(methods)) if methods.iter().map(|method| &method.key).eq(keys))
                }
                InstructionKind::InterfaceNarrow { value } => {
                    matches!((ty(*value).and_then(|ty| types.underlying_kind(ty)), result.and_then(|ty| types.underlying_kind(ty))),
                        (Some(TypeKind::Interface(source)), Some(TypeKind::Interface(target)))
                            if target.iter().all(|method| source.contains(method)))
                }
                InstructionKind::InterfaceReceiver { value } => {
                    matches!(ty(*value).and_then(|ty| types.underlying_kind(ty)), Some(TypeKind::Interface(_)))
                        && matches!(result.and_then(|ty| types.kind(ty)), Some(TypeKind::Pointer(TypeId::BOOL)))
                }
                InstructionKind::InterfaceLookup { value, key } => {
                    let source = ty(*value).and_then(|ty| types.underlying_kind(ty));
                    let target = result.and_then(|ty| types.underlying_kind(ty));
                    matches!((source, target), (Some(TypeKind::Interface(methods)), Some(TypeKind::Function(signature)))
                        if signature.parameters.first().is_some_and(|ty| matches!(types.kind(*ty), Some(TypeKind::Pointer(TypeId::BOOL))))
                            && methods.iter().any(|method| &method.key == key
                                && method.signature.parameters == signature.parameters[1..]
                                && method.signature.variadic == signature.variadic
                                && method.signature.returns == signature.returns))
                }
                InstructionKind::Check(Check::SliceBounds { slice, index }) => {
                    ty(*slice).and_then(element).is_some() && u32_value(*index)
                }
                InstructionKind::AggregateCopy { source, .. } => matches!(
                    types.underlying_kind(source.ty),
                    Some(TypeKind::Array { .. } | TypeKind::Struct(_))
                ),
                InstructionKind::AddressOf(Place {
                    base: PlaceBase::Local(id),
                    ..
                }) => f
                    .locals
                    .get(id.0 as usize)
                    .is_some_and(|local| local.address_taken),
                InstructionKind::Check(Check::SignedDivisionOverflow { lhs, rhs }) => {
                    ty(*lhs).is_some_and(|t| types.is_signed_integer(t) && Some(t) == ty(*rhs))
                }
                InstructionKind::Check(Check::Bounds { length, .. }) => {
                    ty(*length) == Some(TypeId::U32)
                }
                _ => true,
            };
            if !valid {
                error(
                    Some(block.id),
                    "instruction violates its operand/type/effect contract",
                );
            }
        }
    }
    errors
}

pub(super) fn project(project: &Project) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let functions = project
        .packages
        .iter()
        .flat_map(|p| p.functions.iter().chain(p.initializer.iter()))
        .collect::<Vec<_>>();
    let mut symbols = BTreeMap::new();
    for f in &functions {
        let signature = FunctionType {
            variadic: false,
            parameters: f
                .parameters
                .iter()
                .filter_map(|id| f.locals.get(id.0 as usize).map(|l| l.ty))
                .collect(),
            returns: f.returns.clone(),
        };
        if symbols.insert(f.name.as_str(), signature).is_some() {
            errors.push(ValidationError {
                function: f.name.clone(),
                block: None,
                message: "duplicate function symbol".into(),
            });
        }
    }
    for f in functions {
        for block in &f.blocks {
            for i in &block.instructions {
                let reference = match &i.kind {
                    InstructionKind::Call {
                        callee: Callee::Direct(symbol),
                        signature,
                        ..
                    } => Some((symbol, signature.clone())),
                    InstructionKind::Constant(Constant::Function {
                        symbol, signature, ..
                    }) => Some((symbol, environment_signature(signature))),
                    InstructionKind::PackClosure { symbol, .. } => i
                        .results
                        .first()
                        .and_then(|id| f.values.get(id.0 as usize))
                        .and_then(|value| match project.types.underlying_kind(value.ty) {
                            Some(TypeKind::Function(sig)) => {
                                Some((symbol, environment_signature(sig)))
                            }
                            _ => None,
                        }),
                    _ => None,
                };
                if let Some((symbol, signature)) = reference {
                    if !symbols
                        .get(symbol.as_str())
                        .is_some_and(|actual| actual.same_abi(&signature))
                    {
                        errors.push(ValidationError {
                            function: f.name.clone(),
                            block: Some(block.id),
                            message: format!("unknown function or signature mismatch: {symbol}"),
                        });
                    }
                }
            }
        }
    }
    errors
}
