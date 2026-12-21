//! Build the startup body for packages with run-time initializers.
use crate::{ir::hir, semantic::TypeTable, source::Span};

pub(super) fn lower(
    logical_path: &str,
    items: &[hir::Item],
    types: &TypeTable,
) -> Option<hir::FuncItem> {
    let initializers = items
        .iter()
        .filter_map(|item| {
            let hir::Item::Var(item) = item else {
                return None;
            };
            let Some(hir::ValueList::Expressions(values)) = &item.initializer else {
                return None;
            };
            Some(item.globals.iter().zip(values))
        })
        .flatten();
    if !initializers
        .clone()
        .any(|(_, value)| !crate::constant::is_constant(value, types))
    {
        return None;
    }
    let span = initializers.clone().next()?.1.span;
    // Each binding is committed before the next initializer, including blanks.
    let statements = initializers
        .map(|(global, value)| {
            let target = global.as_ref().map(|global| hir::Expr {
                kind: hir::ExprKind::Global(global.symbol.clone()),
                ty: global.ty,
                span: global.span,
            });
            hir::Stmt::Assign {
                targets: vec![target],
                values: hir::ValueList::Expressions(vec![value.clone()]),
                op: None,
                overloaded: None,
                span: value.span,
            }
        })
        .collect();
    Some(hir::FuncItem {
        name: "\u{1f}global.init".into(),
        receiver: None,
        signature: hir::Signature {
            parameters: Vec::new(),
            variadic: false,
            returns: Vec::new(),
            span,
        },
        body: hir::Body::Typed(hir::TypedBody {
            locals: Vec::new(),
            block: hir::Block { statements, span },
            epilogue: None,
            named_results: Default::default(),
        }),
        span: Span::synthetic(),
        canonical_name: super::canonical_symbol_name(logical_path, "\u{1f}global.init"),
    })
}
