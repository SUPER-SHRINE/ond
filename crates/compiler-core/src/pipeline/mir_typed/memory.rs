//! Symbolic places and aggregate temporaries; no target offsets or byte sizes.
use super::FunctionBuilder;
use crate::{ir::hir, mir::*, source::Span};

impl FunctionBuilder<'_> {
    pub(super) fn temporary(&mut self, ty: TypeId, span: Span) -> Place {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(Local {
            id,
            name: None,
            ty,
            kind: LocalKind::Temporary,
            address_taken: false,
            span,
        });
        Place {
            base: PlaceBase::Local(id),
            projections: Vec::new(),
            ty,
        }
    }

    pub(super) fn access(place: &Place) -> AccessKind {
        if place.requires_ordered_access() {
            AccessKind::Ordered
        } else {
            AccessKind::Local
        }
    }

    pub(super) fn load_place_value(&mut self, place: Place, span: Span) -> ValueId {
        let ty = place.ty;
        let access = Self::access(&place);
        self.emit_value(ty, InstructionKind::Load { place, access }, span)
    }

    // Aggregate ValueIds are immutable by-value snapshots, not storage aliases.
    pub(super) fn store_value(&mut self, destination: Place, value: ValueId, span: Span) {
        let access = Self::access(&destination);
        if matches!(
            self.types.underlying_kind(destination.ty),
            Some(TypeKind::Array { .. } | TypeKind::Struct(_))
        ) {
            let source = self.temporary(destination.ty, span);
            self.emit_effect(
                InstructionKind::Store {
                    place: source.clone(),
                    value,
                    access: AccessKind::Local,
                },
                span,
            );
            self.emit_effect(
                InstructionKind::AggregateCopy {
                    destination,
                    source,
                    access,
                },
                span,
            );
        } else {
            self.emit_effect(
                InstructionKind::Store {
                    place: destination,
                    value,
                    access,
                },
                span,
            );
        }
    }

    pub(super) fn lower_place(&mut self, expr: &hir::Expr) -> Option<Place> {
        self.lower_place_with_checks(expr, None)
    }

    // Only direct simple-assignment destinations defer checks; operand reads use lower_expr.
    pub(super) fn lower_place_with_checks(
        &mut self,
        expr: &hir::Expr,
        mut deferred: Option<&mut Vec<(Check, Span)>>,
    ) -> Option<Place> {
        match &expr.kind {
            hir::ExprKind::Global(symbol) => Some(Place {
                base: PlaceBase::Static {
                    symbol: symbol.clone(),
                    ty: expr.ty,
                },
                projections: Vec::new(),
                ty: expr.ty,
            }),
            hir::ExprKind::Local(id) => Some(Place {
                base: PlaceBase::Local(LocalId(id.0)),
                projections: Vec::new(),
                ty: expr.ty,
            }),
            hir::ExprKind::Dereference(pointer) => Some(Place {
                base: PlaceBase::Pointer(self.lower_expr(pointer)?),
                projections: Vec::new(),
                ty: expr.ty,
            }),
            hir::ExprKind::Field { base, index } => {
                let mut place = self.lower_place_with_checks(base, deferred)?;
                place.projections.push(Projection::Field {
                    index: *index,
                    ty: expr.ty,
                });
                place.ty = expr.ty;
                Some(place)
            }
            hir::ExprKind::Index { base, index } => {
                let (mut place, length) = match self.types.underlying_kind(base.ty)? {
                    TypeKind::Buffer => {
                        let handle = self.lower_expr(base)?;
                        let index = self.lower_expr(index)?;
                        return Some(Place {
                            base: PlaceBase::BufferElement { handle, index },
                            projections: Vec::new(),
                            ty: TypeId::U8,
                        });
                    }
                    TypeKind::Slice(_) => {
                        let slice = self.lower_expr(base)?;
                        let index_value = self.lower_expr(index)?;
                        let check = Check::SliceBounds {
                            slice,
                            index: index_value,
                        };
                        if let Some(deferred) = deferred {
                            deferred.push((check, index.span));
                        } else {
                            self.emit_effect(InstructionKind::Check(check), index.span);
                        }
                        return Some(Place {
                            base: PlaceBase::SliceElement {
                                slice,
                                index: index_value,
                            },
                            projections: Vec::new(),
                            ty: expr.ty,
                        });
                    }
                    TypeKind::RawPointer(_) => (
                        Place {
                            base: PlaceBase::Pointer(self.lower_expr(base)?),
                            projections: Vec::new(),
                            ty: expr.ty,
                        },
                        None,
                    ),
                    TypeKind::Pointer(pointee) => {
                        let pointee = *pointee;
                        let TypeKind::Array { length, .. } = self.types.underlying_kind(pointee)?
                        else {
                            return None;
                        };
                        let length = *length;
                        (
                            Place {
                                base: PlaceBase::Pointer(self.lower_expr(base)?),
                                projections: Vec::new(),
                                ty: pointee,
                            },
                            Some(length),
                        )
                    }
                    TypeKind::Array { length, .. } => {
                        let length = *length;
                        (
                            self.lower_place_with_checks(base, deferred.as_deref_mut())?,
                            Some(length),
                        )
                    }
                    _ => return None,
                };
                let index_value = self.lower_expr(index)?;
                if let Some(length) = length {
                    let length = self.emit_value(
                        TypeId::U32,
                        InstructionKind::Constant(Constant::Integer {
                            bits: u64::from(length),
                            ty: TypeId::U32,
                        }),
                        expr.span,
                    );
                    let check = Check::Bounds {
                        index: index_value,
                        length,
                    };
                    if let Some(deferred) = deferred {
                        deferred.push((check, index.span));
                    } else {
                        self.emit_effect(InstructionKind::Check(check), index.span);
                    }
                }
                place.projections.push(if length.is_none() {
                    Projection::Offset { index: index_value }
                } else {
                    Projection::Index {
                        index: index_value,
                        element: expr.ty,
                    }
                });
                place.ty = expr.ty;
                Some(place)
            }
            _ => {
                // HIR rejects writing/addressing these rvalue temporaries.
                let value = self.lower_expr(expr)?;
                let place = self.temporary(expr.ty, expr.span);
                let PlaceBase::Local(id) = place.base else {
                    unreachable!()
                };
                self.emit_effect(InstructionKind::LocalStorageLive(id), expr.span);
                self.store_value(place.clone(), value, expr.span);
                Some(place)
            }
        }
    }

    pub(super) fn lower_memory_expr(&mut self, expr: &hir::Expr) -> Option<ValueId> {
        let kind = match &expr.kind {
            hir::ExprKind::AddressOf(value) => {
                let place = if self.package_initializer
                    && matches!(value.kind, hir::ExprKind::Composite(_))
                {
                    self.lower_literal_referent(value)?
                } else {
                    self.lower_place(value)?
                };
                if let PlaceBase::Local(id) = place.base {
                    self.locals[id.0 as usize].address_taken = true;
                }
                InstructionKind::AddressOf(place)
            }
            hir::ExprKind::Global(_)
            | hir::ExprKind::Dereference(_)
            | hir::ExprKind::Field { .. }
            | hir::ExprKind::Index { .. } => {
                let place = self.lower_place(expr)?;
                InstructionKind::Load {
                    access: Self::access(&place),
                    place,
                }
            }
            hir::ExprKind::Composite(elements) => {
                let place = self.temporary(expr.ty, expr.span);
                let zero = self.emit_value(
                    expr.ty,
                    InstructionKind::Constant(Constant::Zero(expr.ty)),
                    expr.span,
                );
                self.store_value(place.clone(), zero, expr.span);
                for (index, value) in elements {
                    let evaluated = self.lower_expr(value)?;
                    let destination = self.composite_element(place.clone(), *index, value)?;
                    self.store_value(destination, evaluated, value.span);
                }
                InstructionKind::Load {
                    place,
                    access: AccessKind::Local,
                }
            }
            _ => return None,
        };
        Some(self.emit_value(expr.ty, kind, expr.span))
    }

    pub(super) fn composite_element(
        &mut self,
        mut destination: Place,
        index: u32,
        value: &hir::Expr,
    ) -> Option<Place> {
        destination
            .projections
            .push(match self.types.underlying_kind(destination.ty)? {
                TypeKind::Array { .. } => Projection::Index {
                    index: self.emit_value(
                        TypeId::U32,
                        InstructionKind::Constant(Constant::Integer {
                            bits: u64::from(index),
                            ty: TypeId::U32,
                        }),
                        value.span,
                    ),
                    element: value.ty,
                },
                TypeKind::Struct(_) => Projection::Field {
                    index,
                    ty: value.ty,
                },
                _ => return None,
            });
        destination.ty = value.ty;
        Some(destination)
    }
}
