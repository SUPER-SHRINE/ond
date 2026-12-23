use compiler::ir::ast::{BinaryOp, Expr, Literal, Project, Type, UnaryOp};
use compiler::source::Span;

use super::{ProjectCompletionType, primitive_type, project_completion_named_underlying};

pub(super) fn operator_type<'a>(
    project: &'a Project,
    expr: &Expr,
    resolve: impl Fn(&Expr) -> Option<ProjectCompletionType<'a>>,
) -> Option<ProjectCompletionType<'a>> {
    match expr {
        Expr::Unary {
            op, expr: operand, ..
        } => {
            let operand = resolve(operand)?;
            if *op == UnaryOp::BitNot && fixed_mask_type(project, &operand).is_some() {
                return Some(operand);
            }
            let name = scalar_name(&operand.ty)?;
            let result = match op {
                UnaryOp::Plus | UnaryOp::Minus if is_numeric(name) => name,
                UnaryOp::BitNot if is_integer(name) => name,
                UnaryOp::Not if name == "bool" => "bool",
                _ => return None,
            };
            Some(ProjectCompletionType {
                ty: primitive_type(result, expr.span()),
                ..operand
            })
        }
        Expr::Binary { op, lhs, rhs, .. } => {
            binary_type(project, *op, lhs, rhs, expr.span(), resolve)
        }
        _ => None,
    }
}

fn binary_type<'a>(
    project: &'a Project,
    op: BinaryOp,
    lhs: &Expr,
    rhs: &Expr,
    span: Span,
    resolve: impl Fn(&Expr) -> Option<ProjectCompletionType<'a>>,
) -> Option<ProjectCompletionType<'a>> {
    use BinaryOp::*;

    if matches!(op, ShiftLeft | ShiftRight) {
        let left = resolve(lhs)?;
        (scalar_name(&left.ty).is_some_and(is_integer)
            || fixed_mask_type(project, &left).is_some())
        .then_some(())?;
        return matches_bitwise_rhs(rhs, "u32", &resolve).then_some(left);
    }

    let right_is_contextual = contextual_arithmetic(rhs, None);
    let known_is_left = right_is_contextual || !contextual_arithmetic(lhs, None);
    let (known, other, contextual) = if !known_is_left {
        (resolve(rhs)?, lhs, true)
    } else {
        (resolve(lhs)?, rhs, right_is_contextual)
    };
    if known_is_left
        && is_mask_op(op)
        && let Some(mask_type) = scalar_name(&known.ty)
            .filter(|name| is_integer(name))
            .or_else(|| fixed_mask_type(project, &known))
    {
        return matches_bitwise_rhs(rhs, mask_type, &resolve).then_some(known);
    }

    let common = scalar_name(&known.ty)?;
    matches_operand(other, common, contextual, &resolve).then_some(())?;
    let result = match op {
        op if accepts_arithmetic(op, common) => common,
        Eq | Ne if common == "bool" || is_numeric(common) => "bool",
        Lt | Le | Gt | Ge if is_numeric(common) => "bool",
        AndAnd | OrOr if common == "bool" => "bool",
        _ => return None,
    };
    Some(ProjectCompletionType {
        ty: primitive_type(result, span),
        ..known
    })
}

fn matches_bitwise_rhs<'a>(
    expr: &Expr,
    expected: &str,
    resolve: &impl Fn(&Expr) -> Option<ProjectCompletionType<'a>>,
) -> bool {
    if let Expr::Binary { op, lhs, rhs, .. } = expr {
        let shift = matches!(op, BinaryOp::ShiftLeft | BinaryOp::ShiftRight);
        if (shift || is_mask_op(*op)) && contextual_arithmetic(lhs, None) {
            let rhs_type = if shift { "u32" } else { expected };
            return contextual_arithmetic(lhs, Some(expected))
                && matches_bitwise_rhs(rhs, rhs_type, resolve);
        }
    }
    matches_operand(expr, expected, contextual_arithmetic(expr, None), resolve)
}

fn matches_operand<'a>(
    expr: &Expr,
    expected: &str,
    contextual: bool,
    resolve: &impl Fn(&Expr) -> Option<ProjectCompletionType<'a>>,
) -> bool {
    if contextual {
        contextual_arithmetic(expr, Some(expected))
    } else {
        resolve(expr).is_some_and(|actual| scalar_name(&actual.ty) == Some(expected))
    }
}

fn fixed_mask_type(project: &Project, ty: &ProjectCompletionType<'_>) -> Option<&'static str> {
    let mut current = ty;
    let mut underlying;
    for _ in 0..=16 {
        if let Some(name) = scalar_name(&current.ty) {
            return fixed_mask_name(name);
        }
        underlying = project_completion_named_underlying(project, current)?;
        current = &underlying;
    }
    None
}

fn fixed_mask_name(name: &str) -> Option<&'static str> {
    match name {
        "q16" => Some("u32"),
        "q32" => Some("u64"),
        _ => None,
    }
}

fn is_mask_op(op: BinaryOp) -> bool {
    use BinaryOp::*;
    matches!(op, BitAnd | BitOr | BitXor | BitAndNot)
}

fn accepts_arithmetic(op: BinaryOp, name: &str) -> bool {
    use BinaryOp::*;
    match op {
        Add | Sub | Mul | Div => is_numeric(name),
        Rem => is_integer(name) || matches!(name, "q16" | "q32"),
        BitAnd | BitOr | BitXor | BitAndNot | ShiftLeft | ShiftRight => is_integer(name),
        _ => false,
    }
}

pub(super) fn scalar_name(ty: &Type) -> Option<&str> {
    let Type::Named(path) = ty else {
        return None;
    };
    let [name] = path.segments.as_slice() else {
        return None;
    };
    (name.name == "bool" || is_numeric(&name.name)).then_some(&name.name)
}

fn is_numeric(name: &str) -> bool {
    is_integer(name) || matches!(name, "f32" | "f64" | "q16" | "q32")
}

fn is_integer(name: &str) -> bool {
    matches!(
        name,
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"
    )
}
fn contextual_arithmetic(expr: &Expr, name: Option<&str>) -> bool {
    match expr {
        Expr::Literal(Literal::Int(..)) => name.is_none_or(is_numeric),
        Expr::Literal(Literal::Float(..)) => {
            name.is_none_or(|name| matches!(name, "f32" | "f64" | "q16" | "q32"))
        }
        Expr::Unary {
            op: UnaryOp::Plus | UnaryOp::Minus,
            expr,
            ..
        } => contextual_arithmetic(expr, name),
        Expr::Unary {
            op: UnaryOp::BitNot,
            expr,
            ..
        } => {
            name.is_none_or(|name| is_integer(name) || fixed_mask_name(name).is_some())
                && contextual_arithmetic(expr, name)
        }
        Expr::Binary { op, lhs, rhs, .. } => {
            let shift = matches!(op, BinaryOp::ShiftLeft | BinaryOp::ShiftRight);
            let mask = is_mask_op(*op);
            let fixed_mask = name.and_then(fixed_mask_name);
            let rhs_name = if shift {
                Some("u32")
            } else if mask {
                fixed_mask.or(name)
            } else {
                name
            };
            (accepts_arithmetic(*op, name.unwrap_or("i32"))
                || fixed_mask.is_some() && (shift || mask))
                && contextual_arithmetic(lhs, name)
                && contextual_arithmetic(rhs, rhs_name)
        }
        _ => false,
    }
}
