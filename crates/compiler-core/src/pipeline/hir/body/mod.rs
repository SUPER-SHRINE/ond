//! Shared function-local state, scopes and diagnostic handling.
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::ir::{ast, hir};
use crate::project::PackageId;
use crate::source::{SourceDb, Span};
use std::collections::{BTreeMap, BTreeSet};

use super::types::{TypePackage, resolve_type_in_scope};
mod buffer;
mod calls;
mod closures;
mod composites;
mod composition;
mod compound_assignment;
mod constants;
mod defer;
mod expressions;
mod generation;
mod globals;
mod inline_asm;
mod integer_literal;
mod iteration;
mod maps;
mod memory;
mod method_values;
mod slices;
mod statements;
mod strings;
mod switch;
mod values;

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_typed_body(
    package_id: PackageId,
    signature: &hir::Signature,
    result_names: &BTreeMap<usize, ast::Ident>,
    source: &ast::Block,
    has_receiver: bool,
    universe: &[TypePackage],
    types: &mut crate::semantic::TypeTable,
    sources: &SourceDb,
    diagnostics: &mut Diagnostics,
) -> Option<(hir::Body, Vec<hir::Static>)> {
    let mut lowerer = BodyLowerer::new_with_sources(package_id, universe, types, sources);
    for (index, parameter) in signature.parameters.iter().enumerate() {
        if lowerer
            .add_local(
                parameter.name.clone(),
                parameter.ty,
                hir::LocalKind::Parameter,
                parameter.span,
            )
            .is_none()
        {
            break;
        }
        if index != 0 || !has_receiver {
            lowerer.declare_local(&parameter.name, "parameter", parameter.span);
        }
    }
    if lowerer.failure.is_none() {
        lowerer.declare_results(result_names, &signature.returns);
    }
    let block = lowerer
        .failure
        .is_none()
        .then(|| lowerer.lower_block(source, &signature.returns))
        .flatten();
    if let Some(diagnostic) = lowerer.failure.take() {
        lowerer.recovered_diagnostics.push(diagnostic);
    }
    let valid = lowerer.recovered_diagnostics.is_empty();
    diagnostics.extend(std::mem::take(&mut lowerer.recovered_diagnostics));
    match (block, valid) {
        (Some(block), true) => {
            let statics = lowerer.take_statics();
            Some((hir::Body::Typed(lowerer.finish_body(block)), statics))
        }
        (None, true) => {
            diagnostics.push(Diagnostic::error(
                source.span,
                "unsupported or invalid construct in typed HIR lowering",
            ));
            None
        }
        _ => None,
    }
}

pub(super) struct BodyLowerer<'a> {
    defer_value_evaluation: bool,
    discarded_constant_input: bool,
    package_id: PackageId,
    universe: &'a [TypePackage],
    types: &'a mut crate::semantic::TypeTable,
    locals: Vec<hir::Local>,
    names: BTreeMap<String, hir::LocalId>,
    named_results: BTreeMap<usize, hir::LocalId>,
    outer_names: BTreeMap<String, (crate::semantic::TypeId, Span)>,
    captures: BTreeMap<String, hir::LocalId>,
    scope_names: BTreeSet<String>,
    loop_depth: usize,
    in_unsafe: bool,
    defer_state: Option<defer::DeferState>,
    constants: BTreeMap<String, (hir::Expr, Span)>,
    const_stack: BTreeSet<(PackageId, String)>,
    global_stack: BTreeSet<(PackageId, String)>,
    statics: Vec<hir::Static>,
    static_values: BTreeMap<String, hir::Expr>,
    source_values: Vec<hir::Stmt>,
    non_addressable_locals: BTreeSet<hir::LocalId>,
    constant_depth: usize,
    in_array_length: bool,
    pub(super) failure: Option<Diagnostic>,
    recovered_diagnostics: Diagnostics,
    value_context: Option<String>,
    poisoned_names: BTreeSet<String>,
    suppressed_failure: bool,
    sources: Option<&'a SourceDb>,
    write_target: Option<Span>,
}

pub(super) struct TypeScope<'a> {
    names: &'a BTreeMap<String, hir::LocalId>,
    outer_names: &'a BTreeMap<String, (crate::semantic::TypeId, Span)>,
    locals: &'a [hir::Local],
    constants: &'a BTreeMap<String, (hir::Expr, Span)>,
}

impl TypeScope<'_> {
    pub(super) fn apply(&self, lowerer: &mut BodyLowerer<'_>) {
        lowerer.names.clone_from(self.names);
        lowerer.outer_names.clone_from(self.outer_names);
        lowerer.locals.extend_from_slice(self.locals);
        lowerer.constants.clone_from(self.constants);
    }
}

impl<'a> BodyLowerer<'a> {
    fn require_unsafe(&mut self, span: Span) -> Option<()> {
        if self.in_unsafe {
            Some(())
        } else {
            self.fail(span, "operation requires an `unsafe` block")
        }
    }

    pub(super) fn imported_package(&self, qualifier: &str, span: Span) -> Option<PackageId> {
        self.universe
            .iter()
            .find(|package| package.id == self.package_id)?
            .import_from(qualifier, span)
    }

    fn package(&self) -> &TypePackage {
        self.universe
            .iter()
            .find(|package| package.id == self.package_id)
            .unwrap()
    }

    fn declare_local(&self, name: &str, kind: &str, span: Span) {
        if name != "_" {
            self.package()
                .usage
                .borrow_mut()
                .declare_local(name, kind, span);
        }
    }

    fn read_local(&self, span: Span) {
        self.package().usage.borrow_mut().read_local(span);
    }

    fn reference(&self, from: Span, to: Span) {
        self.package().usage.borrow_mut().reference(from, to);
    }

    pub(super) fn new(
        package_id: PackageId,
        universe: &'a [TypePackage],
        types: &'a mut crate::semantic::TypeTable,
    ) -> Self {
        Self {
            package_id,
            universe,
            types,
            locals: Vec::new(),
            names: BTreeMap::new(),
            named_results: BTreeMap::new(),
            outer_names: BTreeMap::new(),
            captures: BTreeMap::new(),
            scope_names: BTreeSet::new(),
            loop_depth: 0,
            in_unsafe: false,
            defer_state: None,
            constants: BTreeMap::new(),
            const_stack: BTreeSet::new(),
            global_stack: BTreeSet::new(),
            statics: Vec::new(),
            static_values: BTreeMap::new(),
            source_values: Vec::new(),
            non_addressable_locals: BTreeSet::new(),
            constant_depth: 0,
            in_array_length: false,
            failure: None,
            recovered_diagnostics: Diagnostics::new(),
            value_context: None,
            poisoned_names: BTreeSet::new(),
            suppressed_failure: false,
            defer_value_evaluation: false,
            discarded_constant_input: false,
            sources: None,
            write_target: None,
        }
    }

    pub(super) fn new_with_sources(
        package_id: PackageId,
        universe: &'a [TypePackage],
        types: &'a mut crate::semantic::TypeTable,
        sources: &'a SourceDb,
    ) -> Self {
        let mut lowerer = Self::new(package_id, universe, types);
        lowerer.sources = Some(sources);
        lowerer
    }

    pub(super) fn take_statics(&mut self) -> Vec<hir::Static> {
        std::mem::take(&mut self.statics)
    }

    fn finish_body(self, mut block: hir::Block) -> hir::TypedBody {
        block.statements.splice(0..0, self.source_values);
        hir::TypedBody {
            locals: self.locals,
            block,
            epilogue: self.defer_state.map(|state| state.epilogue),
            named_results: self.named_results,
        }
    }
    fn fail<T>(&mut self, span: Span, message: impl Into<String>) -> Option<T> {
        if self.failure.is_none() {
            self.failure = Some(Diagnostic::error(span, message));
        }
        None
    }

    fn type_mismatch<T>(
        &mut self,
        span: Span,
        expected: crate::semantic::TypeId,
        actual: crate::semantic::TypeId,
    ) -> Option<T> {
        let expected_name = self.types.display(expected).to_string();
        let actual_name = self.types.display(actual).to_string();
        let context = self.value_context.as_deref().unwrap_or("value");
        let message =
            format!("{context} type mismatch: expected `{expected_name}`, found `{actual_name}`");
        self.fail(span, message)
    }

    pub(super) fn recover_failure(&mut self, fallback_span: Span) {
        if let Some(diagnostic) = self.failure.take() {
            self.recovered_diagnostics.push(diagnostic);
        } else if !self.suppressed_failure {
            self.recovered_diagnostics.push(Diagnostic::error(
                fallback_span,
                "unsupported or invalid construct in typed HIR lowering",
            ));
        }
        self.suppressed_failure = false;
    }

    pub(super) fn suppress_poisoned_failure<T>(&mut self) -> Option<T> {
        self.suppressed_failure = true;
        None
    }

    fn resolve_type(&mut self, ty: &ast::Type) -> Option<crate::semantic::TypeId> {
        let mut diagnostics = Diagnostics::new();
        let scope = TypeScope {
            names: &self.names,
            outer_names: &self.outer_names,
            locals: &self.locals,
            constants: &self.constants,
        };
        let result = resolve_type_in_scope(
            self.package_id,
            ty,
            self.universe,
            self.types,
            false,
            &mut BTreeSet::new(),
            &mut diagnostics,
            Some(&scope),
        );
        if let Some(diagnostic) = diagnostics.into_vec().into_iter().next() {
            self.failure = Some(diagnostic);
        }
        if let Some(ty) = result {
            self.record_generation_type(ty);
        }
        result
    }

    fn add_local(
        &mut self,
        name: String,
        ty: crate::semantic::TypeId,
        kind: hir::LocalKind,
        span: Span,
    ) -> Option<hir::LocalId> {
        if self.declaration_conflicts(&name) {
            return self.fail(span, format!("duplicate local declaration `{name}`"));
        }
        let id = hir::LocalId(self.locals.len() as u32);
        self.locals.push(hir::Local {
            id,
            name: name.clone(),
            ty,
            kind,
            span,
        });
        if name != "_" {
            self.scope_names.insert(name.clone());
            self.constants.remove(&name);
            self.names.insert(name, id);
        }
        Some(id)
    }

    fn declaration_conflicts(&self, name: &str) -> bool {
        name != "_"
            && (self.scope_names.contains(name)
                || self
                    .names
                    .get(name)
                    .is_some_and(|id| self.named_results.values().any(|result| result == id)))
    }

    fn declare_results(
        &mut self,
        names: &BTreeMap<usize, ast::Ident>,
        types: &[crate::semantic::TypeId],
    ) -> Option<()> {
        for (&index, name) in names {
            let ty = types[index];
            let id = self.add_local(name.name.clone(), ty, hir::LocalKind::User, name.span)?;
            self.named_results.insert(index, id);
            self.declare_local(&name.name, "named result", name.span);
            self.source_values.push(closures::declare(
                id,
                hir::Expr {
                    kind: hir::ExprKind::Zero,
                    ty,
                    span: name.span,
                },
                name.span,
            ));
        }
        Some(())
    }
}
