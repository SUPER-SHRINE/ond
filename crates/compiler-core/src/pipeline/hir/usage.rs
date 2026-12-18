//! Resolved source references survive constant folding and other HIR rewrites.
use super::{TypePackage, method_receiver_name};
use crate::{
    diagnostic::{Diagnostic, Diagnostics},
    ir::{ast, hir},
    semantic::{TypeId, TypeKind, TypeTable},
    source::{FileId, Span},
};
use std::collections::{BTreeMap, BTreeSet};

type Site = (FileId, usize, usize);

fn site(span: Span) -> Site {
    (span.file, span.start, span.end)
}

pub(super) fn exported(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}

#[derive(Default)]
pub(super) struct Usage {
    references: BTreeSet<(Site, Site)>,
    locals: BTreeMap<Site, Diagnostic>,
    reads: BTreeSet<Site>,
    imports: BTreeSet<Site>,
}

impl Usage {
    pub(super) fn reference(&mut self, from: Span, to: Span) {
        self.references.insert((site(from), site(to)));
    }

    pub(super) fn declare_local(&mut self, name: &str, kind: &str, span: Span) {
        self.locals.insert(
            site(span),
            Diagnostic::error(span, format!("unused {kind} `{name}`")),
        );
    }

    pub(super) fn read_local(&mut self, span: Span) {
        self.reads.insert(site(span));
    }

    pub(super) fn use_import(&mut self, span: Span) {
        self.imports.insert(site(span));
    }
}

#[derive(Default)]
struct Declarations {
    roots: Vec<usize>,
    errors: Vec<Option<Diagnostic>>,
    targets: BTreeMap<Site, usize>,
    regions: BTreeMap<(FileId, usize), (usize, Vec<usize>)>,
}

impl Declarations {
    fn add(&mut self, target: Span, root: bool, error: Option<Diagnostic>) -> usize {
        let index = self.errors.len();
        self.errors.push(error);
        self.targets.insert(site(target), index);
        if root {
            self.roots.push(index);
        }
        index
    }

    fn region(&mut self, span: Span, owners: Vec<usize>) {
        self.regions
            .insert((span.file, span.start), (span.end, owners));
    }

    fn values(&mut self, span: Span, names: &[ast::Ident], values: &[ast::Expr], kind: &str) {
        let mut owners = Vec::new();
        for (index, name) in names.iter().enumerate() {
            let root = exported(&name.name) || name.name == "_";
            let error = (!root).then(|| {
                Diagnostic::error(name.span, format!("unused package {kind} `{}`", name.name))
            });
            let value = values.get(index).map(ast::Expr::span);
            let target = if kind == "constant" {
                value.unwrap_or(name.span)
            } else {
                name.span
            };
            let owner = self.add(target, root, error);
            owners.push(owner);
            if let Some(value) = value {
                self.region(value, vec![owner]);
            }
        }
        // A shared type annotation belongs to each binding. Initializers have
        // individual owners even when another name in the same spec is public.
        let end = values.first().map_or(span.end, |value| value.span().start);
        self.region(Span::new(span.file, span.start, end), owners);
    }
}

pub(super) fn validate(
    ast: &ast::Package,
    package: &TypePackage,
    hir: &hir::Package,
    type_table: &TypeTable,
    selected: Option<&BTreeSet<FileId>>,
    diagnostics: &mut Diagnostics,
) {
    let usage = package.usage.borrow();
    let mut declarations = Declarations::default();
    let public_types = public_types(hir, package, type_table);
    for file in &ast.files {
        if selected.is_some_and(|selected| !selected.contains(&file.file_id)) {
            continue;
        }
        for import in &file.imports {
            if !usage.imports.contains(&site(import.span))
                && let Ok(path) = crate::string_literal::import_path(&import.path)
            {
                let name = import.alias.as_ref().map_or_else(
                    || path.rsplit('/').next().unwrap_or_default(),
                    |alias| &alias.name,
                );
                diagnostics.push(Diagnostic::error(
                    import.span,
                    format!("unused import `{name}`"),
                ));
            }
        }
        for decl in &file.decls {
            match decl {
                ast::TopLevelDecl::Const(decl) => {
                    for spec in &decl.specs {
                        declarations.values(spec.span, &spec.names, &spec.values, "constant");
                    }
                }
                ast::TopLevelDecl::Var(decl) => {
                    for spec in &decl.specs {
                        declarations.values(spec.span, &spec.names, &spec.values, "variable");
                    }
                }
                ast::TopLevelDecl::Type(decl) => {
                    for spec in &decl.specs {
                        let owner = declarations.add(spec.span, exported(&spec.name.name), None);
                        declarations.region(spec.span, vec![owner]);
                    }
                }
                ast::TopLevelDecl::Func(decl) => {
                    let name = &decl.name.name;
                    let root = exported(name)
                        || (decl.receiver.is_none() && ast.logical_path == "." && name == "main");
                    let kind = if decl.receiver.is_some() {
                        "method"
                    } else {
                        "function"
                    };
                    let error = (!root).then(|| {
                        Diagnostic::error(decl.name.span, format!("unused {kind} `{name}`"))
                    });
                    let target = if decl.receiver.is_some() {
                        decl.span
                    } else {
                        decl.signature.span
                    };
                    let owner = declarations.add(target, root, error);
                    declarations.region(decl.span, vec![owner]);
                }
                ast::TopLevelDecl::Operator(decl) => {
                    let root = decl
                        .signature
                        .params
                        .first()
                        .and_then(method_receiver_name)
                        .and_then(|(name, _)| package.declarations.get(name))
                        .is_some_and(|ty| public_types.contains(&ty.type_id));
                    let owner = declarations.add(decl.span, root, None);
                    declarations.region(decl.span, vec![owner]);
                }
            }
        }
    }

    let mut edges = vec![Vec::new(); declarations.errors.len()];
    for ((file, start, end), target) in &usage.references {
        if let Some(&to) = declarations.targets.get(target)
            && let Some(((owner_file, _), (owner_end, owners))) =
                declarations.regions.range(..=(*file, *start)).next_back()
            && file == owner_file
            && end <= owner_end
        {
            for &from in owners {
                edges[from].push(to);
            }
        }
    }
    let mut reachable = vec![false; edges.len()];
    let mut pending = declarations.roots;
    while let Some(index) = pending.pop() {
        if !std::mem::replace(&mut reachable[index], true) {
            pending.extend(&edges[index]);
        }
    }
    for (diagnostic, reachable) in declarations.errors.into_iter().zip(reachable) {
        if let (Some(diagnostic), false) = (diagnostic, reachable) {
            diagnostics.push(diagnostic);
        }
    }
    for (site, diagnostic) in &usage.locals {
        if !usage.reads.contains(site) {
            diagnostics.push(diagnostic.clone());
        }
    }
}

fn public_types(
    package: &hir::Package,
    declarations: &TypePackage,
    types: &TypeTable,
) -> BTreeSet<TypeId> {
    let mut pending = Vec::new();
    let operator_sites = declarations
        .operators
        .iter()
        .map(|operator| site(operator.span))
        .collect::<BTreeSet<_>>();
    let mut operators = BTreeMap::<TypeId, Vec<&hir::Signature>>::new();
    for item in &package.items {
        match item {
            hir::Item::Type(item) if exported(&item.name) => pending.push(item.ty),
            hir::Item::Const(item) => pending.extend(
                item.names
                    .iter()
                    .zip(&item.values)
                    .filter(|(name, _)| exported(name))
                    .map(|(_, value)| value.ty),
            ),
            hir::Item::Var(item) => pending.extend(
                item.names
                    .iter()
                    .zip(&item.globals)
                    .filter(|(name, _)| exported(name))
                    .filter_map(|(_, global)| global.as_ref().map(|global| global.ty)),
            ),
            hir::Item::Func(item) if exported(&item.name) => {
                pending.extend(item.signature.parameters.iter().map(|p| p.ty));
                pending.extend(&item.signature.returns);
            }
            hir::Item::Func(item) if operator_sites.contains(&site(item.span)) => {
                let receiver = item.signature.parameters[0].ty;
                let base = match types.kind(receiver) {
                    Some(TypeKind::Pointer(pointee)) => *pointee,
                    _ => receiver,
                };
                operators.entry(base).or_default().push(&item.signature);
            }
            _ => {}
        }
    }
    let mut exposed = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !exposed.insert(ty) {
            continue;
        }
        if let Some(signatures) = operators.get(&ty) {
            for signature in signatures {
                pending.extend(signature.parameters.iter().map(|p| p.ty));
                pending.extend(&signature.returns);
            }
        }
        match types.kind(ty) {
            Some(
                TypeKind::Defined { underlying: inner }
                | TypeKind::Pointer(inner)
                | TypeKind::RawPointer(inner)
                | TypeKind::Slice(inner)
                | TypeKind::Array { element: inner, .. },
            ) => pending.push(*inner),
            Some(TypeKind::Map { key, value }) => pending.extend([*key, *value]),
            Some(TypeKind::Struct(value)) => pending.extend(value.fields.iter().map(|f| f.ty)),
            Some(TypeKind::Function(signature)) => {
                pending.extend(&signature.parameters);
                pending.extend(&signature.returns);
            }
            Some(TypeKind::Interface(methods)) => {
                for method in methods {
                    pending.extend(&method.signature.parameters);
                    pending.extend(&method.signature.returns);
                }
            }
            _ => {}
        }
    }
    exposed
}
