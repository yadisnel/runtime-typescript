//! The bytes of the loaded part of the executable, with its relocations applied.

use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::endian::{I64, U32, U64};
use rt_object::read::elf::Rela;

use crate::aarch64::page;
use crate::dynamic::{self, put};
use crate::eh_frame;
use crate::file::File;
use crate::layout::{
    Chunk, Content, Layout, OutputSection, PLT_ENTRY_SIZE, WORD_SIZE, is_relocated,
};
use crate::machine::Change;
use crate::parallel;
use crate::relocation::{RelocationKind, RelocationKindInfo};
use crate::resolve::{Definition, Program, Symbol, SymbolId};
use crate::scan::{GotValue, plan};
use crate::sections::Group;
use crate::{Debug, Error, Options, Output, Result, debug, text};

/// The bytes that a thread writes each time.
const RUN: usize = 512 << 10;

/// Everything the write reads.
#[derive(Clone, Copy)]
pub(crate) struct Writer<'data, 'a> {
    pub(crate) options: &'a Options<'a>,
    pub(crate) program: &'a Program<'data>,
    pub(crate) layout: &'a Layout<'data, 'a>,
}

pub(crate) fn write(
    options: &Options<'_>,
    program: &Program<'_>,
    layout: &Layout<'_, '_>,
) -> Result<Output> {
    let writer = Writer {
        options,
        program,
        layout,
    };
    let image = writer.image()?;
    let mut executable = File::new(writer, Some(image));
    let mut debug_file = None;
    match options.debug {
        Debug::Strip => {}
        Debug::Keep => debug::add(writer, &mut executable)?,
        Debug::Split(name) => {
            let mut file = File::new(writer, None);
            debug::add(writer, &mut file)?;
            let file = file.finish()?;
            executable.add(debug::link(name, &file));
            debug_file = Some(file);
        }
    }
    Ok(Output {
        executable: executable.finish()?,
        debug: debug_file,
        sizes: layout.sizes(program),
    })
}

/// Relocates a section of an object: takes the object, the section, its bytes and its address.
type Relocate<'a> = dyn Fn(usize, usize, &mut [u8], u64) -> Result<()> + Sync + 'a;

/// A part of a section: its bytes in the output and its address.
pub(crate) struct Part<'layout, 'out> {
    pub(crate) chunk: &'layout Chunk,
    pub(crate) out: &'out mut [u8],
    address: u64,
}

/// The parts of a section, with its bytes in `out`.
pub(crate) fn parts<'layout, 'out>(
    section: &'layout OutputSection<'_>,
    out: &'out mut [u8],
) -> impl Iterator<Item = Part<'layout, 'out>> {
    let (mut rest, mut written) = (out, 0);
    section.chunks.iter().map(move |chunk| {
        let (_, tail) = std::mem::take(&mut rest).split_at_mut((chunk.offset - written) as usize);
        let (out, tail) = tail.split_at_mut(chunk.size as usize);
        (rest, written) = (tail, chunk.offset + chunk.size);
        Part {
            chunk,
            out,
            address: section.address + chunk.offset,
        }
    })
}

/// The contents of `.eh_frame` and, for each function, its address and the one of its entry.
struct FrameBytes {
    data: Vec<u8>,
    table: Vec<(u64, u64)>,
}

impl Writer<'_, '_> {
    /// The loaded part of the file, with the space of the headers in zeros.
    fn image(&self) -> Result<Vec<u8>> {
        let mut image = vec![0; self.layout.loaded as usize];
        let frames = self.layout.section(eh_frame::NAME);
        let frames = frames.map(|section| Ok((section.address, self.frames(section.address)?)));
        let frames = frames.transpose()?;
        for section in &self.layout.sections {
            if section.is_alloc() && section.has_bytes() {
                let start = section.offset as usize;
                let out = &mut image[start..start + section.size as usize];
                match (section.name, &frames) {
                    (eh_frame::NAME, Some((_, frames))) => out.copy_from_slice(&frames.data),
                    (b".eh_frame_hdr", Some((address, frames))) => {
                        let table = frames.table.clone();
                        let header = eh_frame::header(section.address, *address, table)?;
                        out.copy_from_slice(&header);
                    }
                    _ => self.section(section, out)?,
                }
            }
        }
        Ok(image)
    }

    pub(crate) fn section(&self, section: &OutputSection<'_>, out: &mut [u8]) -> Result<()> {
        if section.chunks.is_empty() {
            let content = self.own_section(section)?;
            debug_assert_eq!(content.len(), out.len());
            out.copy_from_slice(&content);
            return Ok(());
        }
        if section.name == b".init" || section.name == b".fini" {
            // One function in pieces: what is between them runs.
            out.fill(self.program.machine.code_filler());
        } else if Group::of(section.name, section.sh_type, section.flags) == Group::Code {
            out.fill(self.program.machine.code_padding());
        }
        self.chunks(section, out, &|object, input, out, address| {
            self.relocate(object, input, out, address)
        })
    }

    /// Copies the parts of a section and relocates the ones of the objects with `relocate`.
    pub(crate) fn chunks(
        &self,
        section: &OutputSection<'_>,
        out: &mut [u8],
        relocate: &Relocate<'_>,
    ) -> Result<()> {
        let runs = parallel::runs(parts(section, out), RUN, |part| part.out.len());
        let write = |run: Vec<Part<'_, '_>>| {
            run.into_iter()
                .try_for_each(|part| self.part(part, relocate))
        };
        // The first error in the order of the memory, with any number of threads.
        parallel::each(self.options.threads, runs, write)
            .into_iter()
            .collect()
    }

    fn part(&self, part: Part<'_, '_>, relocate: &Relocate<'_>) -> Result<()> {
        let Part {
            chunk,
            out,
            address,
        } = part;
        match chunk.content {
            Content::Input { object, section } => {
                let data = self.program.objects[object].sections[section].data;
                let out = &mut out[..data.len()];
                out.copy_from_slice(data);
                relocate(object, section, out, address)?;
            }
            Content::Merged(merged) => out.copy_from_slice(&self.layout.merged[merged].data),
            Content::Space(_) => {}
        }
        Ok(())
    }

    /// The contents of a section that the linker writes.
    fn own_section(&self, section: &OutputSection<'_>) -> Result<Vec<u8>> {
        let imports = &self.layout.imports;
        Ok(match section.name {
            b".interp" => {
                let path = self.options.interpreter.unwrap_or_default();
                [path.as_bytes(), &[0]].concat()
            }
            b".note.gnu.build-id" => self.build_id(),
            b".dynsym" => imports.dynsym.clone(),
            b".gnu.hash" => imports.hash.clone(),
            b".gnu.version" => imports.versym.clone(),
            b".gnu.version_r" => imports.verneed.clone(),
            b".dynstr" => imports.dynstr.clone(),
            b".rela.dyn" => self.dynamic_relocations()?,
            b".plt" => self.plt(section.address)?,
            b".got" => self.got()?,
            b".dynamic" => {
                let mut out = Vec::new();
                for (tag, value) in dynamic::entries(self.layout) {
                    let entry = elf::Dyn64 {
                        d_tag: I64::new(LE, tag),
                        d_val: U64::new(LE, value),
                    };
                    put(&mut out, &entry);
                }
                out
            }
            // A section of the objects without bytes.
            _ => Vec::new(),
        })
    }

    fn build_id(&self) -> Vec<u8> {
        let id = self.options.build_id;
        let mut out = Vec::new();
        let name = b"GNU\0";
        let header = elf::NoteHeader64::<LE> {
            n_namesz: U32::new(LE, name.len() as u32),
            n_descsz: U32::new(LE, id.len() as u32),
            n_type: U32::new(LE, elf::NT_GNU_BUILD_ID),
        };
        put(&mut out, &header);
        out.extend_from_slice(name);
        out.extend_from_slice(id);
        out.resize(out.len().next_multiple_of(4), 0);
        out
    }

    fn got_address(&self, entry: usize) -> u64 {
        let start = self.layout.section(b".got").map_or(0, |got| got.address);
        start + entry as u64 * WORD_SIZE
    }

    fn plt_address(&self, id: SymbolId) -> Option<u64> {
        let SymbolId::Global(global) = id else {
            return None;
        };
        let &entry = self.layout.needs.plt_index.get(&global)?;
        Some(self.layout.section(b".plt")?.address + entry as u64 * PLT_ENTRY_SIZE)
    }

    fn plt(&self, address: u64) -> Result<Vec<u8>> {
        let needs = self.layout.needs;
        let mut out = Vec::new();
        for (&global, place) in needs
            .plt
            .iter()
            .zip((address..).step_by(PLT_ENTRY_SIZE as usize))
        {
            let got = needs.got_index[&(SymbolId::Global(global), GotValue::Address)];
            let entry = self.program.machine.plt_entry(self.got_address(got), place);
            out.extend(entry.map_err(|problem| Error::new(format!("in .plt: {problem}")))?);
        }
        Ok(out)
    }

    /// The value of an entry of the GOT as the linker knows it, 0 for a symbol of a shared library.
    fn got_value(&self, id: SymbolId, value: GotValue) -> Result<u64> {
        let symbol = self.symbol(id)?;
        let address = self.address(&symbol, 0)?.unwrap_or_default();
        Ok(match (value, symbol.definition) {
            (GotValue::ThreadOffset, Definition::Shared { .. }) | (GotValue::Address, _) => address,
            (GotValue::ThreadOffset, _) => self.layout.tp_offset(address),
        })
    }

    fn got(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for &(id, value) in &self.layout.needs.got {
            out.extend(self.got_value(id, value)?.to_le_bytes());
        }
        Ok(out)
    }

    fn symbol(&self, id: SymbolId) -> Result<Symbol<'_>> {
        match id {
            SymbolId::Local { object, index } => self.program.symbol(object, index),
            SymbolId::Global(global) => {
                let global = &self.program.globals[global];
                Ok(Symbol {
                    id,
                    definition: global.definition,
                    sym: global.sym,
                })
            }
        }
    }

    /// The address of a symbol plus its addend, `None` for one of a shared library.
    fn address(&self, symbol: &Symbol<'_>, addend: i64) -> Result<Option<u64>> {
        if matches!(symbol.definition, Definition::Shared { .. }) {
            return Ok(None);
        }
        let global = match symbol.id {
            SymbolId::Global(global) => global,
            SymbolId::Local { .. } => usize::MAX,
        };
        let address = self
            .layout
            .address(symbol.definition, &symbol.sym, addend, global);
        address.map(Some).ok_or_else(|| {
            let name = self.program.name(symbol.id);
            Error::new(format!(
                "{name} is in a section that is not in the executable"
            ))
        })
    }

    fn dynamic_relocations(&self) -> Result<Vec<u8>> {
        let types = self.program.machine.dynamic_types();
        let mut entries = Vec::new();
        let mut add = |place: u64, symbol: &Symbol<'_>, addend: i64, imported| -> Result<()> {
            // The ones without symbol go first, and all of them in the order of the memory.
            entries.push(match (self.address(symbol, addend)?, symbol.id) {
                (Some(address), _) => (0, place, types.relative, address.cast_signed()),
                (None, SymbolId::Global(global)) => {
                    (self.layout.imports.index[&global], place, imported, addend)
                }
                (None, SymbolId::Local { .. }) => {
                    return Err(Error::new("a local symbol in a shared library"));
                }
            });
            Ok(())
        };
        for word in &self.layout.needs.words {
            let place = self.layout.place(word.object, word.section, word.offset);
            let (output, offset) = place.ok_or_else(|| Error::new("an address in no section"))?;
            let place = self.layout.sections[output].address + offset;
            add(
                place,
                &self.symbol(word.symbol)?,
                word.addend,
                types.absolute,
            )?;
        }
        for (entry, &(id, value)) in self.layout.needs.got.iter().enumerate() {
            if is_relocated(self.program, (id, value)) {
                let imported = match value {
                    GotValue::Address => types.got_entry,
                    GotValue::ThreadOffset => types.tp_off,
                };
                add(self.got_address(entry), &self.symbol(id)?, 0, imported)?;
            }
        }
        entries.sort_unstable_by_key(|&(symbol, place, ..)| (symbol != 0, place));
        let mut out = Vec::new();
        for (symbol, place, r_type, addend) in entries {
            let rela = Rela {
                r_offset: U64::new(LE, place),
                r_info: Rela::r_info(LE, false, symbol, r_type),
                r_addend: I64::new(LE, addend),
            };
            put(&mut out, &rela);
        }
        Ok(out)
    }

    /// The value of a relocation at `place`.
    fn value(
        &self,
        info: RelocationKindInfo,
        r_type: elf::RelocationType,
        symbol: &Symbol<'_>,
        addend: i64,
        place: u64,
    ) -> Result<u64> {
        let got = |value| {
            let entry = self.layout.needs.got_index.get(&(symbol.id, value));
            let &entry = entry.ok_or_else(|| Error::new("an address without its entry in .got"))?;
            Ok(self.got_address(entry).wrapping_add_signed(addend))
        };
        let from_place = |target: u64| {
            if info.page {
                page(target).wrapping_sub(page(place))
            } else {
                target.wrapping_sub(place)
            }
        };
        Ok(match info.kind {
            RelocationKind::Absolute | RelocationKind::AbsoluteLowPart => {
                self.address(symbol, addend)?.unwrap_or_default()
            }
            RelocationKind::Relative | RelocationKind::PltRelative => {
                let weak = self.program.machine.undefined_weak(r_type, place);
                let target = match (symbol.definition, self.address(symbol, addend)?, weak) {
                    (Definition::Undefined, _, Some(target)) => target.wrapping_add_signed(addend),
                    (_, Some(address), _) => address,
                    (_, None, _) => {
                        let entry = self.plt_address(symbol.id);
                        let entry =
                            entry.ok_or_else(|| Error::new("a call without its entry in .plt"))?;
                        entry.wrapping_add_signed(addend)
                    }
                };
                from_place(target)
            }
            RelocationKind::Got => got(GotValue::Address)?,
            RelocationKind::GotRelative => from_place(got(GotValue::Address)?),
            RelocationKind::GotTpOff => from_place(got(GotValue::ThreadOffset)?),
            RelocationKind::GotTpOffGot => got(GotValue::ThreadOffset)?,
            RelocationKind::TpOff => self
                .layout
                .tp_offset(self.address(symbol, addend)?.unwrap_or_default()),
            RelocationKind::SymbolSize => symbol.sym.st_size.get(LE).wrapping_add_signed(addend),
            // The scan refuses the others.
            _ => {
                return Err(Error::new(
                    "a thread variable used by an unknown sequence of code",
                ));
            }
        })
    }

    /// Relocates a section of the program.
    fn relocate(&self, object: usize, section: usize, out: &mut [u8], address: u64) -> Result<()> {
        let input = &self.program.objects[object].sections[section];
        let mut skip = false;
        for rela in input.relas.iter() {
            if std::mem::take(&mut skip) {
                continue;
            }
            let plan = plan(self.program, object, section, &rela)?;
            let mut offset = rela.r_offset.get(LE) as usize;
            let mut addend = rela.r_addend.get(LE);
            if let Some(change) = plan.change {
                change.apply(out, &mut offset, &mut addend);
                skip = Change::skips_next_relocation(change);
            }
            if plan.info.kind == RelocationKind::None {
                continue;
            }
            let place = address.wrapping_add(offset as u64);
            self.value(
                plan.info,
                rela.r_type(LE, false),
                &plan.symbol,
                addend,
                place,
            )
            .and_then(|value| {
                let out = out.get_mut(offset..).unwrap_or_default();
                plan.info.write_to_buffer(value, out).map_err(Error::new)
            })
            .map_err(|error| self.at(object, section, offset, plan.symbol.id, &error))?;
        }
        Ok(())
    }

    /// An error with the place of the relocation.
    pub(crate) fn at(
        &self,
        object: usize,
        section: usize,
        offset: usize,
        id: SymbolId,
        error: &Error,
    ) -> Error {
        let file = &self.program.objects[object];
        let section = text(file.sections[section].name);
        let symbol = self.program.name(id);
        Error::of(
            &file.name,
            format!("{section}+{offset:#x}: the use of {symbol}: {error}"),
        )
    }

    fn frames(&self, address: u64) -> Result<FrameBytes> {
        let mut out = Vec::new();
        let mut table = Vec::new();
        for placed in &self.layout.frames {
            let entry = &placed.entry;
            let input = &self.program.objects[entry.object].sections[entry.section];
            let start = out.len();
            out.extend_from_slice(&input.data[entry.start..entry.end]);
            let out = &mut out[start..];
            let base = address + placed.offset;
            let mut function_pointer = None;
            if let Some((cie, cie_pointer, function)) = placed.function {
                let distance = placed.offset + cie_pointer as u64 - cie;
                out[cie_pointer..cie_pointer + 4].copy_from_slice(&(distance as u32).to_le_bytes());
                function_pointer = Some(function);
            }
            for rela in &entry.relas {
                let plan = plan(self.program, entry.object, entry.section, rela)?;
                if plan.info.kind == RelocationKind::None {
                    continue;
                }
                let offset = rela.r_offset.get(LE) as usize - entry.start;
                let addend = rela.r_addend.get(LE);
                let error = |error: &Error| {
                    self.at(
                        entry.object,
                        entry.section,
                        entry.start + offset,
                        plan.symbol.id,
                        error,
                    )
                };
                if plan.info.kind == RelocationKind::Absolute {
                    return Err(error(&Error::new(
                        "the address is not position-independent",
                    )));
                }
                let place = base + offset as u64;
                let value = self
                    .value(
                        plan.info,
                        rela.r_type(LE, false),
                        &plan.symbol,
                        addend,
                        place,
                    )
                    .map_err(|problem| error(&problem))?;
                plan.info
                    .write_to_buffer(value, &mut out[offset..])
                    .map_err(|problem| error(&Error::new(problem)))?;
                if function_pointer == Some(offset) {
                    table.push((place.wrapping_add(value), base));
                    function_pointer = None;
                }
            }
            if function_pointer.is_some() {
                let file = &self.program.objects[entry.object].name;
                return Err(Error::of(
                    file,
                    "in .eh_frame: an entry without the address of its function",
                ));
            }
        }
        if !out.is_empty() {
            // The entry of length 0 that ends the section.
            out.extend([0; 4]);
        }
        Ok(FrameBytes { data: out, table })
    }
}
