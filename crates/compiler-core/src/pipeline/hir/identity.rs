//! Stable source type identities used by operator link symbols.

use super::types::TypePackage;
use crate::semantic::{TypeId, TypeKind, TypeTable};
use std::fmt::Write;

// Lengths count UTF-8 bytes. Every node has a tag and every sequence a count,
// so delimiters in package paths, names, or nested encodings cannot collide.
fn text(output: &mut String, value: &str) {
    write!(output, "{}:{value}", value.len()).unwrap();
}

fn sequence(output: &mut String, items: &[TypeId], types: &TypeTable, universe: &[TypePackage]) {
    write!(output, "{}:", items.len()).unwrap();
    for item in items {
        encode(output, *item, types, universe);
    }
}

pub(super) fn arguments(items: &[TypeId], types: &TypeTable, universe: &[TypePackage]) -> String {
    let mut output = String::new();
    sequence(&mut output, items, types, universe);
    output
}

fn encode(output: &mut String, id: TypeId, types: &TypeTable, universe: &[TypePackage]) {
    let definition = types.get(id).expect("resolved type must exist");
    // Named recursion stops here, including a declaration still being resolved.
    if let Some(name) = &definition.name
        && matches!(
            definition.kind,
            TypeKind::Pending | TypeKind::Defined { .. }
        )
    {
        output.push('n');
        text(output, name);
        return;
    }
    match &definition.kind {
        TypeKind::Pointer(pointee) => {
            output.push('p');
            encode(output, *pointee, types, universe);
        }
        TypeKind::RawPointer(pointee) => {
            output.push('x');
            encode(output, *pointee, types, universe);
        }
        TypeKind::Map { key, value } => {
            output.push('y');
            encode(output, *key, types, universe);
            encode(output, *value, types, universe);
        }
        TypeKind::Slice(element) => {
            output.push('t');
            encode(output, *element, types, universe);
        }
        TypeKind::Array { length, element } => {
            write!(output, "a{length}:").unwrap();
            encode(output, *element, types, universe);
        }
        TypeKind::Function(signature) => {
            output.push(if signature.variadic { 'F' } else { 'f' });
            sequence(output, &signature.parameters, types, universe);
            sequence(output, &signature.returns, types, universe);
        }
        TypeKind::Struct(structure) => {
            write!(output, "s{}:", structure.fields.len()).unwrap();
            for field in &structure.fields {
                text(output, &field.name);
                if field.embedded {
                    output.push('b');
                }
                match field.private_owner {
                    Some(owner) => {
                        output.push('o');
                        text(
                            output,
                            &universe
                                .iter()
                                .find(|p| p.id == owner)
                                .expect("private field owner must exist")
                                .logical_path,
                        );
                    }
                    None => output.push('e'),
                }
                encode(output, field.ty, types, universe);
            }
        }
        TypeKind::Interface(methods) => {
            write!(output, "g{}:", methods.len()).unwrap();
            for method in methods {
                text(output, &method.key.name);
                text(
                    output,
                    method.key.private_owner.as_deref().unwrap_or_default(),
                );
                if method.signature.variadic {
                    output.push('F');
                }
                sequence(output, &method.signature.parameters, types, universe);
                sequence(output, &method.signature.returns, types, universe);
            }
        }
        TypeKind::Bool => output.push('b'),
        TypeKind::U8 => output.push('c'),
        TypeKind::I8 => output.push('d'),
        TypeKind::U16 => output.push('h'),
        TypeKind::I16 => output.push('i'),
        TypeKind::U32 => output.push('u'),
        TypeKind::I32 => output.push('j'),
        TypeKind::F32 => output.push('r'),
        TypeKind::U64 => output.push('k'),
        TypeKind::I64 => output.push('l'),
        TypeKind::F64 => output.push('m'),
        TypeKind::Q16 => output.push('v'),
        TypeKind::Q32 => output.push('w'),
        TypeKind::String => output.push('z'),
        TypeKind::Buffer => output.push('B'),
        TypeKind::Pending | TypeKind::Defined { .. } => {
            unreachable!("pending and defined types must have a nominal name")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_identity_has_its_own_tag_in_composite_types() {
        let mut types = TypeTable::new();
        let array = types.intern(
            TypeKind::Array {
                length: 2,
                element: TypeId::BUFFER,
            },
            crate::source::Span::synthetic(),
        );
        assert_eq!(arguments(&[TypeId::BUFFER, array], &types, &[]), "2:Ba2:B");
    }
}
