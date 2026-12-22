//! Type descriptors and stack maps for the Kagura collector.
pub(super) mod backing;
pub(super) mod escape;
mod liveness;
pub(super) use liveness::{Liveness, promoted};

use super::{function::Context, *};
use std::collections::BTreeSet;

pub(crate) const TABLE_PREFIX: &str = "\u{1}ond.gc.table.";
pub(crate) const TYPE_PREFIX: &str = "\u{1}ond.gc.type.";
pub(crate) const SITE_PREFIX: &str = "\u{1}ond.gc.site.";
pub(crate) const DIRECTORY: &str = "\u{1}ond.gc.directory";
pub(crate) const STACK_TOP: &str = "\u{1}ond.gc.stack_top";
pub(crate) const STATE: &str = "\u{1}ond.gc.state";
pub(crate) const VERSION: u32 = 1;
const ENVIRONMENT_DESCRIPTOR: &str = "\u{1}ond.gc.type.environment";

pub(super) fn contains_references(types: &mir::TypeTable, ty: mir::TypeId) -> bool {
    fn visit(types: &mir::TypeTable, ty: mir::TypeId, seen: &mut BTreeSet<mir::TypeId>) -> bool {
        if !seen.insert(ty) {
            return false;
        }
        match types.underlying_kind(ty) {
            Some(
                mir::TypeKind::Pointer(_)
                | mir::TypeKind::String
                | mir::TypeKind::Slice(_)
                | mir::TypeKind::Buffer
                | mir::TypeKind::Map { .. }
                | mir::TypeKind::Interface(_)
                | mir::TypeKind::Function(_),
            ) => true,
            Some(mir::TypeKind::Array { length, element }) => {
                *length != 0 && visit(types, *element, seen)
            }
            Some(mir::TypeKind::Struct(structure)) => structure
                .fields
                .iter()
                .any(|field| visit(types, field.ty, seen)),
            _ => false,
        }
    }
    visit(types, ty, &mut BTreeSet::new())
}

#[derive(Clone, Copy)]
pub(super) struct Root {
    pub offset: u32,
    // None means the slot itself holds the base word of a reference.
    pub ty: Option<mir::TypeId>,
}

struct Site {
    name: String,
    offset: u32,
    frame_size: u32,
    ra: u32,
    roots: Vec<Root>,
}

#[derive(Default)]
pub(super) struct Tables {
    sites: Vec<Site>,
    heap_types: BTreeSet<mir::TypeId>,
    backing_elements: BTreeSet<mir::TypeId>,
    map_entries: BTreeSet<mir::TypeId>,
}

impl Tables {
    pub(super) fn write(
        self,
        types: &mir::TypeTable,
        package: &mir::Package,
        rodata: &mut Section,
        symbols: &mut Vec<Symbol>,
        relocations: &mut Vec<Relocation>,
    ) -> Result<(), Diagnostic> {
        let globals = package
            .globals
            .iter()
            .filter(|global| contains_references(types, global.ty))
            .collect::<Vec<_>>();
        if globals.is_empty() && self.sites.is_empty() {
            return Ok(());
        }
        let mut writer = TableWriter {
            rodata,
            symbols,
            relocations,
            wrote_environment_descriptor: false,
        };
        let mut descriptors = self.heap_types;
        descriptors.extend(self.backing_elements.iter().copied());
        descriptors.extend(globals.iter().map(|global| global.ty));
        descriptors.extend(
            self.sites
                .iter()
                .flat_map(|site| site.roots.iter().filter_map(|root| root.ty)),
        );

        let mut written = BTreeSet::new();
        for ty in descriptors {
            writer.descriptor(types, ty, &mut written)?;
        }
        for ty in self.map_entries {
            let span = Span::synthetic();
            let entry = super::maps::EntryLayout::new(types, ty, span)?;
            let mut roots = vec![(0, ty)];
            for (offset, field) in [
                (entry.key_offset, entry.key),
                (entry.value_offset, entry.value),
            ] {
                if contains_references(types, field) {
                    roots.push((offset, field));
                }
            }
            for (_, root) in &roots {
                writer.descriptor(types, *root, &mut written)?;
            }
            let start = writer.start()?;
            writer.word(3);
            writer.word(count(roots.len())?);
            for (offset, root) in roots {
                writer.word(offset);
                writer.relocate(descriptor_symbol(root))?;
            }
            writer.symbol(map_entry_symbol(ty), start, SymbolBinding::Local)?;
        }
        for element in self.backing_elements {
            let start = writer.start()?;
            writer.word(4);
            writer.word(layout::data(types, element, Span::synthetic())?.size);
            writer.relocate(descriptor_symbol(element))?;
            writer.symbol(backing_symbol(element), start, SymbolBinding::Local)?;
        }
        let start = writer.start()?;
        writer.word(VERSION);
        writer.word(count(globals.len())?);
        writer.word(count(self.sites.len())?);
        for global in globals {
            writer.relocate(global.symbol.clone())?;
            writer.relocate(descriptor_symbol(global.ty))?;
        }
        for site in self.sites {
            writer.symbols.push(Symbol {
                name: site.name.clone(),
                binding: SymbolBinding::Local,
                kind: SymbolKind::Object,
                section: Some(SectionKind::Text),
                offset: site.offset,
                size: 4,
            });
            writer.relocate(site.name)?;
            writer.word(site.frame_size);
            writer.word(site.ra);
            writer.word(count(site.roots.len())?);
            for root in site.roots {
                writer.word(root.offset);
                if let Some(ty) = root.ty {
                    writer.relocate(descriptor_symbol(ty))?;
                } else {
                    writer.word(0);
                }
            }
        }
        writer.symbol(
            format!("{TABLE_PREFIX}{}", package.logical_path),
            start,
            SymbolBinding::Exported,
        )?;
        writer.rodata.memory_size = writer.offset()?;
        Ok(())
    }
}

fn count(n: usize) -> Result<u32, Diagnostic> {
    u32::try_from(n).map_err(|_| error(Span::synthetic(), "GC metadata exceeds 32-bit size"))
}

fn descriptor_symbol(ty: mir::TypeId) -> String {
    format!("{TYPE_PREFIX}{}", ty.0)
}

fn map_entry_symbol(ty: mir::TypeId) -> String {
    format!("{TYPE_PREFIX}map.entry.{}", ty.0)
}

fn backing_symbol(element: mir::TypeId) -> String {
    format!("{TYPE_PREFIX}backing.{}", element.0)
}

struct TableWriter<'a> {
    wrote_environment_descriptor: bool,
    rodata: &'a mut Section,
    symbols: &'a mut Vec<Symbol>,
    relocations: &'a mut Vec<Relocation>,
}

impl TableWriter<'_> {
    fn offset(&self) -> Result<u32, Diagnostic> {
        count(self.rodata.data.len())
    }

    fn start(&mut self) -> Result<u32, Diagnostic> {
        self.rodata.alignment = self.rodata.alignment.max(4);
        let start = layout::align(self.offset()?, 4, Span::synthetic())?;
        self.rodata.data.resize(start as usize, 0);
        Ok(start)
    }

    fn word(&mut self, value: u32) {
        self.rodata.data.extend_from_slice(&value.to_le_bytes());
    }

    fn relocate(&mut self, target: String) -> Result<(), Diagnostic> {
        let offset = self.offset()?;
        self.relocations.push(Relocation {
            section: SectionKind::Rodata,
            offset,
            kind: RelocationKind::Abs32,
            target,
            addend: 0,
        });
        self.word(0);
        Ok(())
    }

    fn symbol(
        &mut self,
        name: String,
        start: u32,
        binding: SymbolBinding,
    ) -> Result<(), Diagnostic> {
        let size = self.offset()? - start;
        self.symbols.push(Symbol {
            name,
            binding,
            kind: SymbolKind::Object,
            section: Some(SectionKind::Rodata),
            offset: start,
            size,
        });
        Ok(())
    }

    fn descriptor(
        &mut self,
        types: &mir::TypeTable,
        ty: mir::TypeId,
        written: &mut BTreeSet<mir::TypeId>,
    ) -> Result<(), Diagnostic> {
        if !written.insert(ty) {
            return Ok(());
        }
        let span = Span::synthetic();
        match types.underlying_kind(ty) {
            Some(
                mir::TypeKind::Pointer(_)
                | mir::TypeKind::String
                | mir::TypeKind::Slice(_)
                | mir::TypeKind::Buffer
                | mir::TypeKind::Map { .. }
                | mir::TypeKind::Interface(_),
            ) => {
                let start = self.start()?;
                self.word(1);
                self.symbol(descriptor_symbol(ty), start, SymbolBinding::Local)
            }
            Some(mir::TypeKind::Function(_)) => {
                if !self.wrote_environment_descriptor {
                    let start = self.start()?;
                    self.word(1);
                    self.symbol(ENVIRONMENT_DESCRIPTOR.into(), start, SymbolBinding::Local)?;
                    self.wrote_environment_descriptor = true;
                }
                let start = self.start()?;
                self.word(3);
                self.word(1);
                self.word(4);
                self.relocate(ENVIRONMENT_DESCRIPTOR.into())?;
                self.symbol(descriptor_symbol(ty), start, SymbolBinding::Local)
            }
            Some(mir::TypeKind::Array { length, element }) => {
                self.descriptor(types, *element, written)?;
                let start = self.start()?;
                self.word(2);
                self.word(*length);
                self.word(layout::data(types, *element, span)?.size);
                self.relocate(descriptor_symbol(*element))?;
                self.symbol(descriptor_symbol(ty), start, SymbolBinding::Local)
            }
            Some(mir::TypeKind::Struct(structure)) => {
                let data = layout::data(types, ty, span)?;
                let fields = structure
                    .fields
                    .iter()
                    .zip(data.fields)
                    .filter(|(field, _)| contains_references(types, field.ty))
                    .collect::<Vec<_>>();
                for (field, _) in &fields {
                    self.descriptor(types, field.ty, written)?;
                }
                let start = self.start()?;
                self.word(3);
                self.word(count(fields.len())?);
                for (field, offset) in fields {
                    self.word(offset);
                    self.relocate(descriptor_symbol(field.ty))?;
                }
                self.symbol(descriptor_symbol(ty), start, SymbolBinding::Local)
            }
            _ => unreachable!("descriptor type contains managed references"),
        }
    }
}

impl Context<'_> {
    fn site_name(&self, i: &mir::Instruction) -> String {
        format!("{SITE_PREFIX}{}.{}", self.f.name, i.id.0)
    }

    pub(super) fn record_safepoint(&mut self, i: &mir::Instruction) -> Result<(), Diagnostic> {
        let site = Site {
            name: self.site_name(i),
            offset: self.e.offset(i.span)?,
            frame_size: self.frame.size,
            ra: self.frame.ra,
            roots: self.gc_roots.at(i.id).to_vec(),
        };
        self.e.gc.sites.push(site);
        Ok(())
    }

    pub(super) fn allocate_local(
        &mut self,
        i: &mir::Instruction,
        local: mir::LocalId,
    ) -> Result<(), Diagnostic> {
        let ty = self.f.locals[local.0 as usize].ty;
        self.allocate_value(i, ty)?;
        self.e.store(1, self.frame.local(local));
        Ok(())
    }

    pub(super) fn allocate_value(
        &mut self,
        i: &mir::Instruction,
        ty: mir::TypeId,
    ) -> Result<(), Diagnostic> {
        self.e
            .immediate(1, layout::data(&self.p.types, ty, i.span)?.size);
        if contains_references(&self.p.types, ty) {
            self.e.gc.heap_types.insert(ty);
            self.e.symbol(2, &descriptor_symbol(ty), i.span)?;
        } else {
            self.e.immediate(2, 0);
        }
        self.gc_allocate(i)
    }

    pub(super) fn allocate_backing(
        &mut self,
        i: &mir::Instruction,
        element: mir::TypeId,
    ) -> Result<(), Diagnostic> {
        if self.frame.backing.temporary.contains(&i.id) {
            debug_assert!(!contains_references(&self.p.types, element));
            self.e
                .stack_address(2, self.frame.temporary_head.expect("temporary owner slot"));
            // The descriptor argument is normally word-aligned. Its low bit tags
            // a frame-head address instead of a collector descriptor address.
            self.e.emit(0, 2, 2, 0, 1);
        } else if contains_references(&self.p.types, element) {
            self.e.gc.backing_elements.insert(element);
            self.e.symbol(2, &backing_symbol(element), i.span)?;
        } else {
            self.e.immediate(2, 0);
        }
        self.gc_allocate(i)
    }

    pub(super) fn allocate_map_entry(
        &mut self,
        i: &mir::Instruction,
        ty: mir::TypeId,
        size: u32,
    ) -> Result<(), Diagnostic> {
        self.e.gc.map_entries.insert(ty);
        self.e.immediate(1, size);
        self.e.symbol(2, &map_entry_symbol(ty), i.span)?;
        self.gc_allocate(i)
    }

    pub(super) fn release_temporary_backing(&mut self, span: Span) {
        let Some(head) = self.frame.temporary_head else {
            return;
        };
        // Return values are already in r1..r4 or the caller's return area.
        // This loop neither calls nor collects. The collector coalesces free
        // blocks on demand, and the allocator can reuse each block immediately.
        self.e.load(5, head);
        let next = self.e.label();
        let done = self.e.label();
        self.e.bind(next);
        self.e.near_branch(5, done, span);
        self.e.emit(7, 6, 5, 0, 0);
        self.e.emit(0, 6, 6, 0, -1); // Clear the allocated flag.
        self.e.emit(11, 6, 5, 0, 0);
        self.e.emit(7, 5, 5, 0, 4);
        self.e.emit(0, 5, 5, 0, -1); // Recover the next block address.
        self.e.near_branch(0, next, span);
        self.e.bind(done);
    }

    fn gc_allocate(&mut self, i: &mir::Instruction) -> Result<(), Diagnostic> {
        self.call_allocator(i, runtime::Helper::GcAlloc)
    }

    pub(super) fn call_allocator(
        &mut self,
        i: &mir::Instruction,
        helper: runtime::Helper,
    ) -> Result<(), Diagnostic> {
        self.e.emit(0, 3, 14, 0, 0);
        self.e.symbol(4, &self.site_name(i), i.span)?;
        self.e.emit(0, 4, 4, 0, 4);
        self.e.symbol(5, DIRECTORY, i.span)?;
        self.e.symbol(6, STATE, i.span)?;
        self.record_safepoint(i)?;
        self.e.call(&helper.symbol(), i.span)
    }
    pub(super) fn record_user_safepoint(&mut self, i: &mir::Instruction) -> Result<(), Diagnostic> {
        if !self.f.name.starts_with("\u{1}ond.runtime.") {
            self.record_safepoint(i)?;
        }
        Ok(())
    }
}
