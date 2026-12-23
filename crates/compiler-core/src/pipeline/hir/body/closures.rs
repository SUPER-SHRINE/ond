//! Lambda bodies and their immutable capture records.
use super::BodyLowerer;
use crate::{
    ir::{ast, hir},
    semantic::{FunctionType, StructField, StructType, TypeId, TypeKind},
    source::Span,
};

pub(super) const ENVIRONMENT_PARAMETER: &str = "\u{1}environment";

impl BodyLowerer<'_> {
    pub(super) fn has_local(&self, name: &str) -> bool {
        self.names.contains_key(name) || self.outer_names.contains_key(name)
    }

    pub(super) fn local_binding(&mut self, name: &str, span: Span) -> Option<hir::LocalId> {
        if let Some(local) = self.names.get(name).or_else(|| self.captures.get(name)) {
            return Some(*local);
        }
        let (ty, _) = *self.outer_names.get(name)?;
        let id = hir::LocalId(self.locals.len() as u32);
        self.locals.push(hir::Local {
            id,
            name: name.to_owned(),
            ty,
            kind: hir::LocalKind::User,
            span,
        });
        self.captures.insert(name.to_owned(), id);
        self.non_addressable_locals.insert(id);
        Some(id)
    }

    pub(super) fn lower_lambda(
        &mut self,
        signature: &ast::Signature,
        source: &ast::Block,
        span: Span,
    ) -> Option<hir::Expr> {
        let mut parameters = Vec::new();
        for parameter in &signature.params {
            parameters.push(hir::Parameter {
                name: parameter.name.name.clone(),
                ty: self.resolve_type(&parameter.ty)?,
                span: parameter.span,
            });
        }
        let returns = signature
            .results
            .iter()
            .map(|result| self.resolve_type(result))
            .collect::<Option<Vec<_>>>()?;
        if !returns.is_empty() && super::super::block_can_complete_normally(source) {
            return self.fail(source.span, "missing return in lambda");
        }
        let ty = self.types.function(
            FunctionType {
                variadic: signature.variadic,
                parameters: parameters.iter().map(|parameter| parameter.ty).collect(),
                returns: returns.clone(),
            },
            span,
        );
        let symbol = self.closure_symbol("lambda", span)?;
        let mut outer_names = self.outer_names.clone();
        for name in self.constants.keys() {
            outer_names.remove(name);
        }
        outer_names.extend(self.names.iter().map(|(name, id)| {
            let local = &self.locals[id.0 as usize];
            (name.clone(), (local.ty, local.span))
        }));
        let mut child = BodyLowerer::new(self.package_id, self.universe, self.types);
        child.sources = self.sources;
        child.outer_names = outer_names;
        child.constants = self.constants.clone();
        child.global_stack = self.global_stack.clone();
        child.const_stack = self.const_stack.clone();
        let environment = child.add_environment_parameter(span)?;
        for parameter in &parameters {
            if child
                .add_local(
                    parameter.name.clone(),
                    parameter.ty,
                    hir::LocalKind::Parameter,
                    parameter.span,
                )
                .is_none()
            {
                self.failure = child.failure.take();
                return None;
            }
            child.declare_local(&parameter.name, "parameter", parameter.span);
        }
        if child
            .declare_results(&signature.result_names, &returns)
            .is_none()
        {
            self.failure = child.failure.take();
            return None;
        }
        let mut block = child.lower_block(source, &returns)?;
        if let Some(diagnostic) = child.failure.take() {
            child.recovered_diagnostics.push(diagnostic);
        }
        if !child.recovered_diagnostics.is_empty() {
            let mut errors = child.recovered_diagnostics.into_vec().into_iter();
            self.failure = errors.next();
            for diagnostic in errors {
                self.recovered_diagnostics.push(diagnostic);
            }
            return None;
        }
        let mut captures = std::mem::take(&mut child.captures)
            .into_iter()
            .collect::<Vec<_>>();
        captures.sort_by_key(|(_, local)| *local);
        let environment_type = if captures.is_empty() {
            None
        } else {
            let environment_type = child.capture_record(
                captures
                    .iter()
                    .map(|(_, local)| child.locals[local.0 as usize].ty)
                    .collect(),
                span,
            );
            let record = environment_record(environment, environment_type, child.types, span);
            let initializers = captures.iter().enumerate().map(|(index, (_, local))| {
                let value = field(
                    record.clone(),
                    index,
                    child.locals[local.0 as usize].ty,
                    span,
                );
                declare(*local, value, span)
            });
            block.statements.splice(0..0, initializers);
            Some(environment_type)
        };
        let statics = child.take_statics();
        let body = child.finish_body(block);
        for item in statics {
            self.add_static(item);
        }
        parameters.insert(0, environment_parameter(span));
        self.add_generated_function(
            symbol.clone(),
            hir::Signature {
                parameters,
                variadic: signature.variadic,
                returns,
                span,
            },
            body,
            span,
        );
        let mut values = Vec::new();
        for (name, _) in captures {
            let id = self.local_binding(&name, span)?;
            values.push(local(id, self.locals[id.0 as usize].ty, span));
        }
        Some(self.closure(symbol, ty, environment_type, values, span))
    }

    pub(super) fn closure_symbol(&self, kind: &str, span: Span) -> Option<String> {
        let package = self.universe.iter().find(|p| p.id == self.package_id)?;
        let file = self.sources?.file(span.file);
        let path = file.display_path().map(str::to_owned).unwrap_or_else(|| {
            file.path()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into()
        });
        Some(super::super::canonical_symbol_name(
            &package.logical_path,
            &format!("\u{1f}{kind}.{}:{path}.{}", path.len(), span.start),
        ))
    }

    pub(super) fn add_generated_function(
        &self,
        symbol: String,
        signature: hir::Signature,
        body: hir::TypedBody,
        span: Span,
    ) {
        let package = self
            .universe
            .iter()
            .find(|p| p.id == self.package_id)
            .unwrap();
        package.generated_functions.borrow_mut().insert(
            symbol.clone(),
            hir::FuncItem {
                name: symbol.clone(),
                canonical_name: symbol,
                signature,
                body: hir::Body::Typed(body),
                span,
                receiver: None,
            },
        );
    }

    pub(super) fn add_environment_parameter(&mut self, span: Span) -> Option<hir::LocalId> {
        self.add_local(
            ENVIRONMENT_PARAMETER.into(),
            TypeId::U32,
            hir::LocalKind::Parameter,
            span,
        )
    }

    pub(super) fn capture_record(&mut self, fields: Vec<TypeId>, span: Span) -> TypeId {
        self.types.intern(
            TypeKind::Struct(StructType {
                fields: fields
                    .into_iter()
                    .enumerate()
                    .map(|(index, ty)| StructField {
                        name: format!("capture{index}"),
                        ty,
                        embedded: false,
                        private_owner: Some(self.package_id),
                        span,
                    })
                    .collect(),
            }),
            span,
        )
    }

    pub(super) fn closure(
        &mut self,
        symbol: String,
        ty: TypeId,
        environment: Option<TypeId>,
        values: Vec<hir::Expr>,
        span: Span,
    ) -> hir::Expr {
        hir::Expr {
            kind: hir::ExprKind::Closure {
                symbol,
                environment: environment.map(|ty| Box::new(self.box_record(ty, values, span))),
            },
            ty,
            span,
        }
    }

    pub(super) fn box_record(
        &mut self,
        ty: TypeId,
        values: Vec<hir::Expr>,
        span: Span,
    ) -> hir::Expr {
        let record = hir::Expr {
            kind: hir::ExprKind::Composite(
                values
                    .into_iter()
                    .enumerate()
                    .map(|(i, value)| (i as u32, value))
                    .collect(),
            ),
            ty,
            span,
        };
        hir::Expr {
            kind: hir::ExprKind::AddressOf(Box::new(record)),
            ty: self.types.pointer(ty, span),
            span,
        }
    }
}

pub(super) fn environment_parameter(span: Span) -> hir::Parameter {
    hir::Parameter {
        name: ENVIRONMENT_PARAMETER.into(),
        ty: TypeId::U32,
        span,
    }
}

pub(super) fn environment_record(
    environment: hir::LocalId,
    record: TypeId,
    types: &mut crate::semantic::TypeTable,
    span: Span,
) -> hir::Expr {
    deref(
        hir::Expr {
            kind: hir::ExprKind::CaptureEnvironment(Box::new(local(
                environment,
                TypeId::U32,
                span,
            ))),
            ty: types.pointer(record, span),
            span,
        },
        record,
        span,
    )
}

pub(super) fn local(id: hir::LocalId, ty: TypeId, span: Span) -> hir::Expr {
    hir::Expr {
        kind: hir::ExprKind::Local(id),
        ty,
        span,
    }
}

pub(super) fn declare(id: hir::LocalId, value: hir::Expr, span: Span) -> hir::Stmt {
    hir::Stmt::LocalDecl {
        locals: vec![Some(id)],
        values: hir::ValueList::Expressions(vec![value]),
        span,
    }
}

pub(super) fn field(base: hir::Expr, index: usize, ty: TypeId, span: Span) -> hir::Expr {
    hir::Expr {
        kind: hir::ExprKind::Field {
            base: Box::new(base),
            index: index as u32,
        },
        ty,
        span,
    }
}

pub(super) fn deref(base: hir::Expr, ty: TypeId, span: Span) -> hir::Expr {
    hir::Expr {
        kind: hir::ExprKind::Dereference(Box::new(base)),
        ty,
        span,
    }
}
