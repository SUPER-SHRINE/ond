//! Embedded selectors and the static interface method set.
use super::{BodyLowerer, calls::ResolvedMethodCandidate};
use crate::{
    ir::hir,
    semantic::{MethodKey, TypeId, TypeKind},
    source::Span,
};

pub(super) type FieldPath = Vec<(u32, TypeId)>;

pub(super) enum Member {
    Field,
    Method(ResolvedMethodCandidate),
}

pub(super) enum Selection {
    Missing,
    Ambiguous,
    Found(FieldPath, Member),
}

impl BodyLowerer<'_> {
    pub(super) fn selector_key(&self, name: &str) -> MethodKey {
        let package = self
            .universe
            .iter()
            .find(|package| package.id == self.package_id)
            .expect("current package");
        MethodKey::new(name, &package.method_owner)
    }

    pub(super) fn select_member(
        &mut self,
        root: TypeId,
        key: &MethodKey,
        include_pointer: bool,
        span: Span,
    ) -> Selection {
        let declarations = self
            .universe
            .iter()
            .filter(|package| {
                key.private_owner
                    .as_ref()
                    .is_none_or(|owner| owner == &package.method_owner)
            })
            .flat_map(|package| {
                package
                    .methods
                    .iter()
                    .filter(|method| method.name.name == key.name)
                    .map(|method| (package.id, method.clone()))
            })
            .collect::<Vec<_>>();
        let mut level = vec![(root, Vec::new())];
        let mut seen = std::collections::BTreeSet::new();
        while !level.is_empty() {
            let mut found = None;
            let mut next = Vec::new();
            let mut path_counts = std::collections::BTreeMap::new();
            // A repeated type within this level has a distinct path. Keep both
            // for diamond ambiguity, but discard deeper paths to the same type.
            for (ty, path) in level.iter().filter(|(ty, _)| !seen.contains(ty)) {
                let mut candidates = Vec::new();
                if let Some(TypeKind::Struct(structure)) = self.types.underlying_kind(*ty) {
                    for (index, field) in structure.fields.iter().enumerate() {
                        let mut child = path.clone();
                        child.push((index as u32, field.ty));
                        let owner = field
                            .private_owner
                            .and_then(|id| self.universe.iter().find(|package| package.id == id))
                            .map(|package| &package.method_owner);
                        if field.name == key.name && owner == key.private_owner.as_ref() {
                            candidates.push((child.clone(), Member::Field));
                        }
                        if field.embedded {
                            let count = path_counts.entry(field.ty).or_insert(0);
                            if *count < 2 {
                                next.push((field.ty, child));
                                *count += 1;
                            }
                        }
                    }
                }
                for (package, declaration) in &declarations {
                    let Some((_, pointer)) = declaration
                        .receiver
                        .as_deref()
                        .and_then(super::super::types::method_receiver_name)
                    else {
                        continue;
                    };
                    if pointer && !include_pointer {
                        continue;
                    }
                    let receiver = if pointer {
                        self.types.pointer(*ty, span)
                    } else {
                        *ty
                    };
                    if let Some(method) =
                        self.resolve_method_candidate(*package, declaration, receiver, span)
                    {
                        candidates.push((path.clone(), Member::Method(method)));
                    }
                }
                for candidate in candidates {
                    if found.replace(candidate).is_some() {
                        return Selection::Ambiguous;
                    }
                }
            }
            if let Some((path, member)) = found {
                return Selection::Found(path, member);
            }
            seen.extend(level.into_iter().map(|(ty, _)| ty));
            level = next;
        }
        Selection::Missing
    }

    pub(super) fn embedded_path(
        mut base: hir::Expr,
        path: &[(u32, TypeId)],
        span: Span,
    ) -> hir::Expr {
        for &(index, ty) in path {
            base = hir::Expr {
                kind: hir::ExprKind::Field {
                    base: Box::new(base),
                    index,
                },
                ty,
                span,
            };
        }
        base
    }

    pub(super) fn lower_interface_conversion(
        &mut self,
        value: hir::Expr,
        ty: TypeId,
        span: Span,
    ) -> Option<hir::ExprKind> {
        let TypeKind::Interface(required) = self.types.underlying_kind(ty)?.clone() else {
            return None;
        };
        if let Some(TypeKind::Interface(source)) = self.types.underlying_kind(value.ty) {
            if required.iter().all(|expected| source.contains(expected)) {
                return Some(hir::ExprKind::InterfaceNarrow(Box::new(value)));
            }
            return self.fail(span, "interface conversion requires a static method subset");
        }
        let (concrete, by_reference) = match self.types.kind(value.ty) {
            Some(TypeKind::Pointer(pointee)) => (*pointee, true),
            _ => (value.ty, false),
        };
        let pointer_type = if matches!(
            self.types.underlying_kind(value.ty),
            Some(TypeKind::Pointer(_))
        ) {
            value.ty
        } else {
            self.types.pointer(concrete, span)
        };
        let mut methods = Vec::new();
        for method in required {
            let name = &method.key.name;
            let (path, implementation) =
                match self.select_member(concrete, &method.key, by_reference, span) {
                    Selection::Found(path, Member::Method(implementation)) => {
                        (path, implementation)
                    }
                    Selection::Ambiguous => {
                        return self.fail(
                            span,
                            format!("ambiguous promoted method `{name}` in interface conversion"),
                        );
                    }
                    _ => {
                        return self.fail(
                            span,
                            format!("interface conversion requires method `{name}`"),
                        );
                    }
                };
            let signature = implementation.signature.function_type();
            if signature.parameters[1..] != method.signature.parameters
                || signature.returns != method.signature.returns
                || signature.variadic != method.signature.variadic
            {
                return self.fail(
                    span,
                    format!("interface conversion has incompatible signature for method `{name}`"),
                );
            }
            self.reference(span, implementation.declaration);
            let function_type = self.types.function(signature.clone(), span);
            methods.push(hir::InterfaceBinding {
                key: method.key,
                path,
                symbol: implementation.symbol,
                signature,
                function_type,
            });
        }
        Some(hir::ExprKind::InterfacePack {
            value: Box::new(value),
            pointer_type,
            methods,
        })
    }
}
