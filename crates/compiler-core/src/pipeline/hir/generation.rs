//! Source-derived generation inputs, independent of lowered instructions and storage.
use super::types::{TypePackage, method_receiver_name};
use crate::{
    export::identity::{nominal, quote, signature, type_expr},
    ir::{ast, hir},
    project::PackageId,
    semantic::{FunctionType, TypeId, TypeKind},
    source::Span,
};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical JSON Generation objects keyed by logical package path.
#[derive(Debug, Clone, Default)]
pub struct GenerationInputs {
    pub packages: BTreeMap<String, String>,
}

#[derive(Default)]
pub(super) struct Collector {
    pub(super) enabled: bool,
    pub(super) nodes: Vec<Node>,
    pub(super) values: Vec<(Span, hir::Expr)>,
    pub(super) types: BTreeSet<TypeId>,
}
pub(super) struct Node {
    pub(super) span: Span,
    pub(super) ty: TypeId,
    pub(super) skipped: bool,
    pub(super) static_value: bool,
    pub(super) value: Option<hir::Expr>,
}

#[derive(Clone)]
enum Declaration {
    Function(String),
    Method {
        receiver: String,
        name: String,
        pointer: bool,
    },
    Operator {
        receiver: String,
        token: &'static str,
        count: usize,
        pointer: bool,
        rhs: Option<TypeId>,
    },
    Global(String),
    Constant(String),
}
#[derive(Clone)]
struct Owner {
    package: PackageId,
    declaration: Declaration,
}
struct Function {
    owner: Owner,
    signature: FunctionType,
    receiver: Option<TypeId>,
    span: Span,
}
struct Value {
    owner: Owner,
    span: Span,
    static_value: bool,
    value: hir::Expr,
}
#[derive(Default)]
pub(crate) struct Collected {
    functions: Vec<Function>,
    types: BTreeMap<PackageId, BTreeSet<TypeId>>,
    values: Vec<Value>,
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.start <= inner.start && inner.end <= outer.end
}

fn function_declaration(decl: &ast::FuncDecl) -> Declaration {
    if let Some(receiver) = &decl.receiver {
        let (name, pointer) = method_receiver_name(receiver).expect("resolved receiver");
        Declaration::Method {
            receiver: name.into(),
            name: decl.name.name.clone(),
            pointer,
        }
    } else {
        Declaration::Function(decl.name.name.clone())
    }
}
fn operator_declaration(decl: &ast::OperatorDecl, signature: &hir::Signature) -> Declaration {
    let receiver = &decl.signature.params[0];
    let (name, pointer) = method_receiver_name(receiver).expect("resolved operator receiver");
    let token = match decl.name {
        ast::OperatorName::Add => "+",
        ast::OperatorName::Sub => "-",
        ast::OperatorName::Mul => "*",
        ast::OperatorName::Div => "/",
        ast::OperatorName::Rem => "%",
    };
    Declaration::Operator {
        receiver: name.into(),
        token,
        count: decl.signature.params.len(),
        pointer,
        rhs: signature.parameters.get(1).map(|parameter| parameter.ty),
    }
}

pub(super) fn collect(
    project: &hir::Project,
    ast: &ast::Project,
    universe: &[TypePackage],
) -> Collected {
    let mut collected = Collected::default();
    let mut regions = Vec::<(Span, Owner)>::new();
    for package in &project.packages {
        let source = universe
            .iter()
            .find(|source| source.id == package.id)
            .expect("source package");
        let source_ast = ast
            .packages
            .iter()
            .find(|source| source.logical_path == package.logical_path)
            .expect("source AST");
        let roots = collected.types.entry(package.id).or_default();
        roots.extend(source.generation.borrow().types.iter());
        for item in &package.items {
            match item {
                hir::Item::Type(item) => {
                    roots.insert(item.ty);
                }
                hir::Item::Const(item) => roots.extend(item.values.iter().map(|value| value.ty)),
                hir::Item::Var(item) => {
                    roots.extend(item.globals.iter().flatten().map(|global| global.ty))
                }
                hir::Item::Func(function) => {
                    let declaration = source_ast
                        .files
                        .iter()
                        .flat_map(|file| &file.decls)
                        .find_map(|decl| match decl {
                            ast::TopLevelDecl::Func(decl) if decl.span == function.span => {
                                Some(function_declaration(decl))
                            }
                            ast::TopLevelDecl::Operator(decl) if decl.span == function.span => {
                                Some(operator_declaration(decl, &function.signature))
                            }
                            _ => None,
                        })
                        .expect("lowered function source declaration");
                    let owner = Owner {
                        package: package.id,
                        declaration,
                    };
                    let receiver = matches!(
                        owner.declaration,
                        Declaration::Method { .. } | Declaration::Operator { .. }
                    )
                    .then(|| {
                        function
                            .signature
                            .parameters
                            .first()
                            .map(|parameter| parameter.ty)
                    })
                    .flatten();
                    let signature = FunctionType {
                        variadic: function.signature.variadic,
                        parameters: function
                            .signature
                            .parameters
                            .iter()
                            .skip(usize::from(receiver.is_some()))
                            .map(|parameter| parameter.ty)
                            .collect(),
                        returns: function.signature.returns.clone(),
                    };
                    roots.extend(signature.parameters.iter().chain(&signature.returns));
                    roots.extend(receiver);
                    let hir::Body::Typed(body) = &function.body;
                    roots.extend(
                        body.locals
                            .iter()
                            .filter(|local| !local.name.starts_with('\u{1}'))
                            .map(|local| local.ty),
                    );
                    collected.functions.push(Function {
                        owner,
                        signature,
                        receiver,
                        span: function.span,
                    });
                }
            }
        }
        for decl in source_ast.files.iter().flat_map(|file| &file.decls) {
            match decl {
                ast::TopLevelDecl::Const(decl) => {
                    for spec in &decl.specs {
                        for (name, value) in spec.names.iter().zip(&spec.values) {
                            regions.push((
                                value.span(),
                                Owner {
                                    package: package.id,
                                    declaration: Declaration::Constant(name.name.clone()),
                                },
                            ));
                        }
                    }
                }
                ast::TopLevelDecl::Var(decl) => {
                    for spec in &decl.specs {
                        for (name, value) in spec.names.iter().zip(&spec.values) {
                            regions.push((
                                value.span(),
                                Owner {
                                    package: package.id,
                                    declaration: Declaration::Global(name.name.clone()),
                                },
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for source in universe {
        let capture = source.generation.borrow();
        for node in &capture.nodes {
            collected
                .types
                .entry(source.id)
                .or_default()
                .insert(node.ty);
            if node.skipped {
                continue;
            }
            let owner = collected
                .functions
                .iter()
                .find(|function| contains(function.span, node.span))
                .map(|function| function.owner.clone())
                .or_else(|| {
                    regions
                        .iter()
                        .find(|(span, _)| contains(*span, node.span))
                        .map(|(_, owner)| owner.clone())
                });
            let value = capture
                .values
                .iter()
                .rev()
                .find(|(span, value)| *span == node.span && value.ty == node.ty)
                .map(|(_, value)| value.clone())
                .or_else(|| node.value.clone());
            if let (Some(owner), Some(value)) = (owner, value) {
                collected.values.push(Value {
                    owner,
                    value,
                    span: node.span,
                    static_value: node.static_value,
                });
            }
        }
    }
    collected
}

impl Owner {
    fn json(&self, project: &hir::Project) -> Result<String, String> {
        let package = quote(
            &project
                .packages
                .iter()
                .find(|package| package.id == self.package)
                .ok_or("missing owner package")?
                .logical_path,
        );
        let declaration = match &self.declaration {
            Declaration::Function(name)
            | Declaration::Global(name)
            | Declaration::Constant(name) => {
                let tag = match self.declaration {
                    Declaration::Function(_) => "Function",
                    Declaration::Global(_) => "Global",
                    _ => "Constant",
                };
                format!(
                    "{{{}:{{\"name\":{},\"package\":{package}}}}}",
                    quote(tag),
                    quote(name)
                )
            }
            Declaration::Method {
                receiver,
                name,
                pointer,
            } => format!(
                "{{\"Method\":{{\"name\":{},\"package\":{package},\"pointer_receiver\":{pointer},\"receiver\":{}}}}}",
                quote(name),
                quote(receiver)
            ),
            Declaration::Operator {
                receiver,
                token,
                count,
                pointer,
                rhs,
            } => {
                let rhs = match rhs {
                    Some(ty) => format!(",\"right_operand_type\":{}", type_expr(project, *ty)?),
                    None => String::new(),
                };
                format!(
                    "{{\"Operator\":{{\"operand_count\":{count},\"package\":{package},\"pointer_receiver\":{pointer},\"receiver\":{}{rhs},\"token\":{}}}}}",
                    quote(receiver),
                    quote(token)
                )
            }
        };
        Ok(declaration)
    }
}

fn normalized_value(project: &hir::Project, value: &hir::Expr) -> Result<String, String> {
    let kind = match &value.kind {
        hir::ExprKind::Zero
        | hir::ExprKind::Nil
        | hir::ExprKind::Integer(0)
        | hir::ExprKind::Float32(0)
        | hir::ExprKind::Float64(0)
        | hir::ExprKind::Fixed(0)
        | hir::ExprKind::Bool(false) => quote("Zero"),
        hir::ExprKind::Integer(bits) => format!("{{\"Integer\":{bits}}}"),
        hir::ExprKind::Float32(bits) => format!("{{\"Float32\":{bits}}}"),
        hir::ExprKind::Float64(bits) => format!("{{\"Float64\":{bits}}}"),
        hir::ExprKind::Fixed(bits) => format!(
            "{{\"Fixed{}\":{bits}}}",
            project.types.fixed_fraction(value.ty).unwrap()
        ),
        hir::ExprKind::Bool(value) => format!("{{\"Bool\":{value}}}"),
        hir::ExprKind::StringBytes(bytes) if bytes.is_empty() => quote("Zero"),
        hir::ExprKind::StringBytes(bytes) => {
            let bytes = bytes
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(",");
            format!("{{\"String\":[{bytes}]}}")
        }
        hir::ExprKind::Composite(elements) => {
            let mut children = Vec::new();
            for (index, child) in elements {
                let value = normalized_value(project, child)?;
                if !value.starts_with("{\"kind\":\"Zero\",") {
                    children.push((*index, value));
                }
            }
            children.sort_by_key(|(index, _)| *index);
            if children.is_empty() {
                quote("Zero")
            } else {
                format!(
                    "{{\"Composite\":[{}]}}",
                    children
                        .iter()
                        .map(|(index, value)| format!("[{index},{value}]"))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
        }
        _ => return Err("generation value was not evaluated at a source boundary".into()),
    };
    Ok(format!(
        "{{\"kind\":{kind},\"ty\":{}}}",
        type_expr(project, value.ty)?
    ))
}

fn json_set(values: impl IntoIterator<Item = String>) -> String {
    format!(
        "[{}]",
        values
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(",")
    )
}

impl Collected {
    pub(crate) fn normalize(self, project: &hir::Project) -> Result<GenerationInputs, String> {
        let mut packages = BTreeMap::new();
        for package in &project.packages {
            let functions = self
                .functions
                .iter()
                .filter(|function| function.owner.package == package.id)
                .collect::<Vec<_>>();
            let mut types = BTreeSet::<String>::new();
            let mut visited = BTreeSet::new();
            let mut pending = self
                .types
                .get(&package.id)
                .into_iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            for function in &functions {
                types.insert(format!(
                    "{{\"Function\":{}}}",
                    signature(
                        project,
                        &function.signature.parameters,
                        &function.signature.returns,
                        function.signature.variadic,
                    )?
                ));
            }
            let (interface, ids) =
                crate::export::package_and_type_ids(project, &package.logical_path)?;
            pending.extend(&ids);
            let mut nominals = BTreeMap::new();
            while let Some(id) = pending.pop() {
                if !visited.insert(id) {
                    continue;
                }
                types.insert(type_expr(project, id)?);
                match project.types.kind(id).ok_or("missing generation type")? {
                    TypeKind::Pointer(inner) | TypeKind::RawPointer(inner) => pending.push(*inner),
                    TypeKind::Array { element, .. } | TypeKind::Slice(element) => {
                        pending.push(*element)
                    }
                    TypeKind::Map { key, value } => pending.extend([*key, *value]),
                    TypeKind::Function(function) => {
                        pending.extend(function.parameters.iter().chain(&function.returns))
                    }
                    TypeKind::Struct(structure) => {
                        pending.extend(structure.fields.iter().map(|field| field.ty))
                    }
                    TypeKind::Interface(methods) => {
                        for method in methods {
                            pending.extend(
                                method
                                    .signature
                                    .parameters
                                    .iter()
                                    .chain(&method.signature.returns),
                            );
                        }
                    }
                    TypeKind::Defined { underlying } => {
                        pending.push(*underlying);
                        let identity = nominal(project, id)?;
                        let mut methods = Vec::new();
                        for function in &self.functions {
                            let Some(receiver) = function.receiver else {
                                continue;
                            };
                            let base = match project.types.kind(receiver) {
                                Some(TypeKind::Pointer(base)) => *base,
                                _ => receiver,
                            };
                            let Declaration::Method { name, pointer, .. } =
                                &function.owner.declaration
                            else {
                                continue;
                            };
                            if base != id {
                                continue;
                            }
                            pending.extend(
                                function
                                    .signature
                                    .parameters
                                    .iter()
                                    .chain(&function.signature.returns),
                            );
                            let identity = function.owner.json(project)?;
                            let signature = signature(
                                project,
                                &function.signature.parameters,
                                &function.signature.returns,
                                function.signature.variadic,
                            )?;
                            let owner =
                                if name.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                                    "null".into()
                                } else {
                                    quote(
                                        &project
                                            .packages
                                            .iter()
                                            .find(|p| p.id == function.owner.package)
                                            .ok_or("missing method owner package")?
                                            .logical_path,
                                    )
                                };
                            methods.push((
                                name,
                                format!(
                                    "{{\"identity\":{identity},\"name\":{},\"pointer_receiver\":{pointer},\"private_owner\":{owner},\"signature\":{signature}}}",
                                    quote(name),
                                ),
                            ));
                        }
                        methods.sort_by_key(|(name, _)| *name);
                        nominals.insert(
                            identity.clone(),
                            format!(
                                "{{\"identity\":{identity},\"methods\":[{}],\"underlying\":{}}}",
                                methods
                                    .into_iter()
                                    .map(|(_, value)| value)
                                    .collect::<Vec<_>>()
                                    .join(","),
                                type_expr(project, *underlying)?
                            ),
                        );
                    }
                    _ => {}
                }
            }
            let candidates = self
                .values
                .iter()
                .filter(|value| value.owner.package == package.id)
                .map(|value| Ok((value, value.owner.json(project)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let mut constants = Vec::new();
            for (value, owner) in &candidates {
                let covered = candidates.iter().any(|(outer, outer_owner)| {
                    owner == outer_owner
                        && outer.span != value.span
                        && contains(outer.span, value.span)
                });
                if !covered || value.static_value {
                    constants.push(format!(
                        "{{\"owner\":{owner},\"value\":{}}}",
                        normalized_value(project, &value.value)?
                    ));
                }
            }
            let mut exports = Vec::new();
            for (name, export) in &interface.exports {
                use ond_interface::Export;
                let value = match export {
                    Export::Type(id) => {
                        format!("{{\"Type\":{}}}", type_expr(project, ids[*id as usize])?)
                    }
                    Export::Global(id) => {
                        format!("{{\"Global\":{}}}", type_expr(project, ids[*id as usize])?)
                    }
                    Export::Function(function) => format!(
                        "{{\"Function\":{}}}",
                        signature(
                            project,
                            &function
                                .parameters
                                .iter()
                                .map(|id| ids[*id as usize])
                                .collect::<Vec<_>>(),
                            &function
                                .returns
                                .iter()
                                .map(|id| ids[*id as usize])
                                .collect::<Vec<_>>(),
                            function.variadic,
                        )?
                    ),
                    Export::Constant(value) => {
                        format!("{{\"Constant\":{}}}", wire_value(project, value, &ids)?)
                    }
                };
                exports.push(format!("{}:{value}", quote(name)));
            }
            packages.insert(package.logical_path.clone(),format!("{{\"constants\":{},\"interface\":{{\"exports\":{{{}}},\"package\":{}}},\"nominals\":[{}],\"types\":{}}}",json_set(constants),exports.join(","),quote(&package.logical_path),nominals.into_values().collect::<Vec<_>>().join(","),json_set(types)));
        }
        Ok(GenerationInputs { packages })
    }
}

fn wire_value(
    project: &hir::Project,
    value: &ond_interface::Value,
    ids: &[TypeId],
) -> Result<String, String> {
    use ond_interface::ValueKind;
    let kind = match &value.kind {
        ValueKind::Zero | ValueKind::Nil => hir::ExprKind::Zero,
        ValueKind::Integer(bits) => hir::ExprKind::Integer(*bits),
        ValueKind::Float32(bits) => hir::ExprKind::Float32(*bits),
        ValueKind::Float64(bits) => hir::ExprKind::Float64(*bits),
        ValueKind::Fixed16(bits) => hir::ExprKind::Fixed(u64::from(*bits)),
        ValueKind::Fixed32(bits) => hir::ExprKind::Fixed(*bits),
        ValueKind::Bool(value) => hir::ExprKind::Bool(*value),
        ValueKind::String(bytes) => hir::ExprKind::StringBytes(bytes.clone()),
        ValueKind::Composite(elements) => {
            let children = elements
                .iter()
                .map(|(index, child)| Ok(format!("[{index},{}]", wire_value(project, child, ids)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let kind = if children.is_empty() {
                quote("Zero")
            } else {
                format!("{{\"Composite\":[{}]}}", children.join(","))
            };
            return Ok(format!(
                "{{\"kind\":{kind},\"ty\":{}}}",
                type_expr(project, ids[value.ty as usize])?
            ));
        }
    };
    normalized_value(
        project,
        &hir::Expr {
            kind,
            ty: ids[value.ty as usize],
            span: Span::synthetic(),
        },
    )
}
