//! Operator symbol identities and declaration-level type helpers.

use crate::{
    ir::{ast, hir},
    semantic::TypeId,
};

pub(super) const DUPLICATE_DECLARATION: &str =
    "duplicate operator declaration for the same receiver, arity and right operand type";

pub(super) fn valid_arity(operator: ast::OperatorName, parameter_count: usize) -> bool {
    match operator {
        ast::OperatorName::Add | ast::OperatorName::Sub => matches!(parameter_count, 1 | 2),
        ast::OperatorName::Mul | ast::OperatorName::Div | ast::OperatorName::Rem => {
            parameter_count == 2
        }
    }
}
pub(super) fn declaration_key(
    receiver: &str,
    operator: ast::OperatorName,
    signature: &hir::Signature,
) -> (String, ast::OperatorName, usize, Option<TypeId>) {
    (
        receiver.to_owned(),
        operator,
        signature.parameters.len(),
        signature.parameters.get(1).map(|parameter| parameter.ty),
    )
}

pub(super) fn canonical_operator_symbol(
    package_path: &str,
    operator: ast::OperatorName,
    parameters: &[crate::semantic::TypeId],
    types: &crate::semantic::TypeTable,
    universe: &[super::types::TypePackage],
) -> String {
    let package = if package_path == "." {
        "main"
    } else {
        package_path
    };
    let name = operator_symbol_name(operator);
    let parameters = super::identity::arguments(parameters, types, universe);
    format!(
        "{}:{package}.\u{1f}operator.{name}.{parameters};",
        package.len()
    )
}

fn operator_symbol_name(operator: ast::OperatorName) -> &'static str {
    match operator {
        ast::OperatorName::Add => "add",
        ast::OperatorName::Sub => "sub",
        ast::OperatorName::Mul => "mul",
        ast::OperatorName::Div => "div",
        ast::OperatorName::Rem => "rem",
    }
}
