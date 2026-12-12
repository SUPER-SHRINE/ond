//! Builtin name lookup, source locations, and array `len`.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{TypeId, TypeKind},
    source::Span,
};

impl BodyLowerer<'_> {
    pub(super) fn builtin_name<'b>(&self, source: &'b ast::Expr) -> Option<&'b str> {
        let ast::Expr::Call { callee, .. } = source else {
            return None;
        };
        let ast::Expr::Name(path) = callee.as_ref() else {
            return None;
        };
        if path.segments.len() != 1 {
            return None;
        }
        let name = path.segments[0].name.as_str();
        let shadowed = self.has_local(name)
            || self.constants.contains_key(name)
            || self
                .universe
                .iter()
                .find(|p| p.id == self.package_id)
                .is_some_and(|p| p.value_visible_from(name, path.span));
        (!shadowed).then_some(name)
    }

    pub(super) fn lower_len_builtin(&mut self, source: &ast::Expr) -> Option<hir::Expr> {
        let ast::Expr::Call { args, span, .. } = source else {
            return None;
        };
        if self.builtin_name(source)? != "len" {
            return None;
        }
        if args.len() != 1 {
            return self.fail(*span, "len expects 1 argument");
        }
        let value = self.lower_expr(&args[0], None)?;
        if self.map_types(value.ty).is_some() {
            return Some(hir::Expr {
                kind: hir::ExprKind::MapLen(Box::new(self.finish_value(value)?)),
                ty: TypeId::U32,
                span: *span,
            });
        }
        if let Some(call) =
            self.matching_operator_call(ast::OperatorName::Len, vec![value.clone()], *span)?
        {
            let [ty] = call.signature.returns.as_slice() else {
                return self.fail(*span, "len operator must return one value");
            };
            return Some(hir::Expr {
                ty: *ty,
                kind: hir::ExprKind::Call(Box::new(call)),
                span: *span,
            });
        }
        if let Some(TypeKind::Array { length, .. }) = self.types.underlying_kind(value.ty) {
            return Some(hir::Expr {
                kind: hir::ExprKind::EvaluatedLength {
                    value: Box::new(value),
                    length: *length,
                },
                ty: TypeId::U32,
                span: *span,
            });
        }
        if matches!(
            self.types.underlying_kind(value.ty),
            Some(TypeKind::Slice(_) | TypeKind::String)
        ) {
            return Some(hir::Expr {
                kind: hir::ExprKind::SliceMeasure {
                    slice: Box::new(value),
                    capacity: false,
                },
                ty: TypeId::U32,
                span: *span,
            });
        }
        self.fail(
            *span,
            "len requires an array, slice, string, or matching operator",
        )
    }

    pub(super) fn value_builtin(&self, source: &ast::Expr) -> bool {
        matches!(
            self.builtin_name(source),
            Some("len" | "cap" | "append" | "here")
        )
    }

    pub(super) fn lower_here_builtin(&mut self, source: &ast::Expr) -> Option<hir::Expr> {
        let ast::Expr::Call {
            callee, args, span, ..
        } = source
        else {
            return None;
        };
        if !args.is_empty() {
            return self.fail(*span, "here expects 0 arguments");
        }
        if self.constant_depth != 0 {
            return self.fail(*span, "constant initializer requires a compile-time value");
        }
        let Some(sources) = self.sources else {
            return self.fail(*span, "here is not available in a type declaration");
        };
        let file = sources.file(span.file);
        let line = file.line_col(callee.span().start).0;
        let Ok(line) = u32::try_from(line) else {
            return self.fail(*span, "source line exceeds u32 range");
        };
        let package = self
            .universe
            .iter()
            .find(|package| package.id == self.package_id)?;
        let logical_file = file
            .display_path()
            .map(std::path::Path::new)
            .unwrap_or_else(|| file.path());
        let Some(basename) = logical_file.file_name() else {
            return self.fail(*span, "source file has no basename");
        };
        let basename = basename.to_string_lossy();
        let path = if package.method_owner == "." {
            basename.into_owned()
        } else {
            format!("{}/{basename}", package.method_owner)
        };
        Some(hir::Expr {
            kind: hir::ExprKind::Here {
                path: path.into_bytes(),
                line,
            },
            ty: TypeId::STRING,
            span: *span,
        })
    }

    pub(super) fn lower_string_bytes(
        &mut self,
        bytes: Vec<u8>,
        span: Span,
        expected: Option<TypeId>,
    ) -> Option<hir::Expr> {
        if u32::try_from(bytes.len()).is_err() {
            return self.fail(span, "string literal is too large");
        }
        if let Some(expected) = expected
            && expected != TypeId::STRING
        {
            return self.type_mismatch(span, expected, TypeId::STRING);
        }
        Some(hir::Expr {
            kind: hir::ExprKind::StringBytes(bytes),
            ty: TypeId::STRING,
            span,
        })
    }
}
