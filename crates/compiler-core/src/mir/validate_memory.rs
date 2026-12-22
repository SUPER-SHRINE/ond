//! Check each place projection, not just its final declared type.
use super::*;

impl Validator<'_> {
    pub(super) fn validate_place(&mut self, block: BlockId, place: &Place) {
        self.validate_type_id(Some(block), place.ty, "place");
        let mut current = match &place.base {
            PlaceBase::Local(id) => match self.local(*id) {
                Some(local) => Some(local.ty),
                None => {
                    self.error(Some(block), format!("missing local {id:?}"));
                    None
                }
            },
            PlaceBase::Static { ty, .. } => {
                self.validate_type_id(Some(block), *ty, "static place");
                Some(*ty)
            }
            PlaceBase::BufferElement { handle, index } => {
                if self.value_type(block, *index) != Some(TypeId::U32)
                    || self
                        .value_type(block, *handle)
                        .and_then(|ty| self.types.underlying_id(ty))
                        != Some(TypeId::BUFFER)
                    || !place.projections.is_empty()
                {
                    self.error(Some(block), "invalid buffer element place".into());
                }
                Some(TypeId::U8)
            }
            PlaceBase::SliceElement { slice, index } => {
                if self.value_type(block, *index) != Some(TypeId::U32) {
                    self.error(Some(block), "slice index requires u32".into());
                }
                match self
                    .value_type(block, *slice)
                    .and_then(|ty| self.types.underlying_kind(ty))
                {
                    Some(TypeKind::Slice(element)) => Some(*element),
                    _ => {
                        self.error(Some(block), "slice place requires a slice value".into());
                        None
                    }
                }
            }
            PlaceBase::Pointer(value) => {
                match self
                    .value_type(block, *value)
                    .and_then(|ty| self.types.underlying_kind(ty))
                {
                    Some(TypeKind::RawPointer(pointee)) => {
                        let pointee = *pointee;
                        if !self.types.is_raw_memory_scalar(pointee)
                            || !matches!(
                                place.projections.as_slice(),
                                [] | [Projection::Offset { .. }]
                            )
                        {
                            self.error(Some(block), "invalid raw pointer place".into());
                        }
                        Some(pointee)
                    }
                    Some(TypeKind::Pointer(pointee)) => Some(*pointee),
                    _ => {
                        self.error(Some(block), "place pointer has non-pointer type".into());
                        None
                    }
                }
            }
        };
        for (position, projection) in place.projections.iter().enumerate() {
            let Some(ty) = current else {
                break;
            };
            current = match projection {
                Projection::Dereference => match self.types.underlying_kind(ty) {
                    Some(TypeKind::Pointer(pointee)) => Some(*pointee),
                    _ => {
                        self.error(
                            Some(block),
                            "dereference projection requires pointer".into(),
                        );
                        None
                    }
                },
                Projection::Field { index, ty: result } => {
                    let actual = match self.types.underlying_kind(ty) {
                        Some(TypeKind::Struct(structure)) => {
                            structure.fields.get(*index as usize).map(|f| f.ty)
                        }
                        _ => None,
                    };
                    if actual != Some(*result) {
                        self.error(Some(block), "invalid field projection type or index".into());
                    }
                    actual
                }
                Projection::Index { index, element } => {
                    self.expect_integer(block, *index, "array index");
                    let actual = match self.types.underlying_kind(ty) {
                        Some(TypeKind::Array { element, .. }) => Some(*element),
                        _ => None,
                    };
                    if actual != Some(*element) {
                        self.error(Some(block), "invalid array projection type".into());
                    }
                    actual
                }
                Projection::Offset { index } => {
                    let raw = match place.base {
                        PlaceBase::Pointer(value) => self
                            .value_type(block, value)
                            .is_some_and(|ty| self.types.is_raw_pointer(ty)),
                        _ => false,
                    };
                    if position != 0 || !raw {
                        self.error(Some(block), "raw offset requires a pointer base".into());
                    }
                    if self
                        .value_type(block, *index)
                        .is_some_and(|ty| ty != TypeId::U32)
                    {
                        self.error(Some(block), "raw pointer index requires u32".into());
                    }
                    Some(ty)
                }
            };
        }
        if current.is_some_and(|ty| ty != place.ty) {
            self.error(
                Some(block),
                "place result type differs from its projections".into(),
            );
        }
    }
}
