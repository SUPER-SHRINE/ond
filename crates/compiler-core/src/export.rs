//! Export only public bindings and their transitive type/constant closure.
use crate::{
    ir::hir,
    semantic::{TypeId, TypeKind},
};
use ond_interface::{
    ConcreteMethod, Export, Field, Interface, Kind, Signature, Type, Value, ValueKind,
};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) mod identity;

pub fn package(project: &hir::Project, path: &str) -> Result<Interface, String> {
    package_and_type_ids(project, path).map(|(interface, _)| interface)
}

pub(crate) fn package_and_type_ids(
    project: &hir::Project,
    path: &str,
) -> Result<(Interface, Vec<TypeId>), String> {
    let package = project
        .packages
        .iter()
        .find(|p| p.logical_path == path)
        .ok_or_else(|| format!("missing export package {path}"))?;
    let mut writer = Writer {
        project,
        ids: BTreeMap::new(),
        types: Vec::new(),
    };
    let mut exports = BTreeMap::new();
    let public = |s: &str| s.as_bytes().first().is_some_and(u8::is_ascii_uppercase);
    for item in &package.items {
        match item {
            hir::Item::Type(item) if public(&item.name) => {
                exports.insert(item.name.clone(), Export::Type(writer.ty(item.ty)?));
            }
            hir::Item::Func(item) if item.receiver.is_none() && public(&item.name) => {
                let signature = writer.signature(
                    item.signature.parameters.iter().map(|p| p.ty),
                    item.signature.returns.iter().copied(),
                    item.signature.variadic,
                )?;
                exports.insert(item.name.clone(), Export::Function(signature));
            }
            hir::Item::Const(item) => {
                for (name, value) in item.names.iter().zip(&item.values) {
                    if public(name) {
                        exports.insert(name.clone(), Export::Constant(writer.value(value)?));
                    }
                }
            }
            hir::Item::Var(item) => {
                for (name, global) in item.names.iter().zip(&item.globals) {
                    if public(name)
                        && let Some(global) = global
                    {
                        exports.insert(name.clone(), Export::Global(writer.ty(global.ty)?));
                    }
                }
            }
            _ => {}
        }
    }
    let mut attached = BTreeSet::new();
    loop {
        let mut progress = false;
        for item in &package.items {
            let hir::Item::Func(item) = item else {
                continue;
            };
            let Some(receiver) = item.receiver else {
                continue;
            };
            if attached.contains(&item.canonical_name) {
                continue;
            }
            let (base, pointer_receiver) = match project.types.get(receiver).map(|ty| &ty.kind) {
                Some(TypeKind::Pointer(base)) => (*base, true),
                Some(_) => (receiver, false),
                None => return Err(format!("missing method receiver type {receiver}")),
            };
            let Some(local) = writer.ids.get(&base).copied() else {
                continue;
            };
            let signature = writer.signature(
                item.signature
                    .parameters
                    .iter()
                    .skip(1)
                    .map(|parameter| parameter.ty),
                item.signature.returns.iter().copied(),
                item.signature.variadic,
            )?;
            let owner = writer.types[local as usize]
                .name
                .as_deref()
                .and_then(|name| name.rsplit_once('.'))
                .map(|(package, _)| package.to_owned());
            writer.types[local as usize].methods.push(ConcreteMethod {
                name: item.name.clone(),
                private_owner: if public(&item.name) { None } else { owner },
                signature,
                pointer_receiver,
                symbol: item.canonical_name.clone(),
            });
            attached.insert(item.canonical_name.clone());
            progress = true;
        }
        if !progress {
            break;
        }
    }
    let mut type_ids = vec![TypeId::BOOL; writer.types.len()];
    for (id, local) in &writer.ids {
        type_ids[*local as usize] = *id;
    }
    let interface = Interface {
        package: path.into(),
        types: writer.types,
        exports,
    };
    interface.validate()?;
    Ok((interface, type_ids))
}
struct Writer<'a> {
    project: &'a hir::Project,
    ids: BTreeMap<TypeId, u32>,
    types: Vec<Type>,
}
impl Writer<'_> {
    fn signature(
        &mut self,
        parameters: impl Iterator<Item = TypeId>,
        returns: impl Iterator<Item = TypeId>,
        variadic: bool,
    ) -> Result<Signature, String> {
        Ok(Signature {
            parameters: parameters.map(|ty| self.ty(ty)).collect::<Result<_, _>>()?,
            returns: returns.map(|ty| self.ty(ty)).collect::<Result<_, _>>()?,
            variadic,
        })
    }
    fn ty(&mut self, id: TypeId) -> Result<u32, String> {
        if let Some(id) = self.ids.get(&id) {
            return Ok(*id);
        }
        let definition = self
            .project
            .types
            .get(id)
            .ok_or_else(|| format!("missing type {id}"))?
            .clone();
        let local = u32::try_from(self.types.len()).map_err(|e| e.to_string())?;
        self.ids.insert(id, local);
        // Reserve before traversing pointer-recursive nominal definitions.
        self.types.push(Type {
            name: None,
            kind: Kind::Bool,
            methods: Vec::new(),
        });
        let kind = match definition.kind {
            TypeKind::Pending => return Err("cannot export pending type".into()),
            TypeKind::Bool => Kind::Bool,
            TypeKind::U8 => Kind::U8,
            TypeKind::I8 => Kind::I8,
            TypeKind::U16 => Kind::U16,
            TypeKind::I16 => Kind::I16,
            TypeKind::U32 => Kind::U32,
            TypeKind::I32 => Kind::I32,
            TypeKind::F32 => Kind::F32,
            TypeKind::U64 => Kind::U64,
            TypeKind::I64 => Kind::I64,
            TypeKind::F64 => Kind::F64,
            TypeKind::Q16 => Kind::Q16,
            TypeKind::Q32 => Kind::Q32,
            TypeKind::String => Kind::String,
            TypeKind::Buffer => Kind::Buffer,
            TypeKind::Pointer(p) => Kind::Pointer(self.ty(p)?),
            TypeKind::RawPointer(p) => Kind::RawPointer(self.ty(p)?),
            TypeKind::Map { key, value } => Kind::Map {
                key: self.ty(key)?,
                value: self.ty(value)?,
            },
            TypeKind::Slice(element) => Kind::Slice(self.ty(element)?),
            TypeKind::Array { length, element } => Kind::Array {
                length,
                element: self.ty(element)?,
            },
            TypeKind::Defined { underlying } => Kind::Defined(self.ty(underlying)?),
            TypeKind::Function(s) => Kind::Function(self.signature(
                s.parameters.into_iter(),
                s.returns.into_iter(),
                s.variadic,
            )?),
            TypeKind::Struct(s) => {
                let mut fields = Vec::new();
                for field in s.fields {
                    let owner = field
                        .private_owner
                        .map(|id| {
                            self.project
                                .packages
                                .iter()
                                .find(|p| p.id == id)
                                .map(|p| p.logical_path.clone())
                                .ok_or_else(|| "missing field owner package".to_string())
                        })
                        .transpose()?;
                    fields.push(Field {
                        name: field.name,
                        ty: self.ty(field.ty)?,
                        embedded: field.embedded,
                        private_owner: owner,
                    });
                }
                Kind::Struct(fields)
            }
            TypeKind::Interface(methods) => Kind::Interface(
                methods
                    .into_iter()
                    .map(|method| {
                        Ok(ond_interface::InterfaceMethod {
                            name: method.key.name,
                            private_owner: method.key.private_owner,
                            signature: self.signature(
                                method.signature.parameters.into_iter(),
                                method.signature.returns.into_iter(),
                                method.signature.variadic,
                            )?,
                        })
                    })
                    .collect::<Result<_, String>>()?,
            ),
        };
        self.types[local as usize] = Type {
            name: if matches!(kind, Kind::Defined(_)) {
                Some(identity::nominal_name(self.project, id)?)
            } else {
                None
            },
            kind,
            methods: Vec::new(),
        };
        Ok(local)
    }
    fn value(&mut self, expr: &hir::Expr) -> Result<Value, String> {
        let kind = match &expr.kind {
            hir::ExprKind::Zero => ValueKind::Zero,
            hir::ExprKind::Integer(v) => ValueKind::Integer(*v),
            hir::ExprKind::Float32(v) => ValueKind::Float32(*v),
            hir::ExprKind::Float64(v) => ValueKind::Float64(*v),
            hir::ExprKind::Fixed(v) if self.project.types.fixed_fraction(expr.ty) == Some(16) => {
                ValueKind::Fixed16(*v as u32)
            }
            hir::ExprKind::Fixed(v) => ValueKind::Fixed32(*v),
            hir::ExprKind::Bool(v) => ValueKind::Bool(*v),
            hir::ExprKind::StringBytes(bytes) if bytes.is_empty() => ValueKind::Zero,
            hir::ExprKind::StringBytes(bytes) => ValueKind::String(bytes.clone()),
            hir::ExprKind::Nil => ValueKind::Nil,
            hir::ExprKind::Composite(items) => ValueKind::Composite(
                items
                    .iter()
                    .map(|(index, value)| Ok((*index, self.value(value)?)))
                    .collect::<Result<_, String>>()?,
            ),
            _ => return Err("export constant was not fully evaluated".into()),
        };
        let kind = match kind {
            ValueKind::Integer(0)
            | ValueKind::Float32(0)
            | ValueKind::Float64(0)
            | ValueKind::Fixed16(0)
            | ValueKind::Fixed32(0)
            | ValueKind::Bool(false)
            | ValueKind::Nil => ValueKind::Zero,
            ValueKind::Composite(mut items) => {
                items.retain(|(_, value)| value.kind != ValueKind::Zero);
                items.sort_by_key(|(index, _)| *index);
                if items.is_empty() {
                    ValueKind::Zero
                } else {
                    ValueKind::Composite(items)
                }
            }
            kind => kind,
        };
        Ok(Value {
            ty: self.ty(expr.ty)?,
            kind,
        })
    }
}
