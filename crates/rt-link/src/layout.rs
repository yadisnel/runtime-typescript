//! Where everything goes: the sections of the output, their addresses and the segments that load them.

use rt_fast_hash::Map;
use rt_object::elf::{self, ProgramFlags, ProgramType, SectionFlags, SectionType};
use rt_object::read::elf::{FileHeader, ProgramHeader, Rela, Sym};

use crate::dynamic::{self, Imports};
use crate::eh_frame::{self, Frames, Placed};
use crate::input::Section;
use crate::machine::Machine;
use crate::merge::{Merged, Pieces};
use crate::resolve::{Boundary, Definition, Program, SymbolId};
use crate::scan::{GotValue, Needs, is_absolute};
use crate::sections::{self, Group};
use crate::{Debug, Options, Result, Sizes, text};

const HEADER_SIZE: u64 = size_of::<FileHeader>() as u64;
const SEGMENT_SIZE: u64 = size_of::<ProgramHeader>() as u64;
pub(crate) const PLT_ENTRY_SIZE: u64 = 16;
pub(crate) const WORD_SIZE: u64 = 8;

/// A part of a section of the output.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Content {
    Input {
        object: usize,
        section: usize,
    },
    /// The merged parts of several sections.
    Merged(usize),
    /// Zeros for the common symbol that a global is.
    Space(usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Chunk {
    pub(crate) content: Content,
    pub(crate) offset: u64,
    pub(crate) size: u64,
    align: u64,
    priority: u32,
}

/// A section of the output.
#[derive(Clone, Debug)]
pub(crate) struct OutputSection<'data> {
    pub(crate) name: &'data [u8],
    pub(crate) sh_type: SectionType,
    pub(crate) flags: SectionFlags,
    pub(crate) align: u64,
    pub(crate) size: u64,
    /// Its parts, empty for a section that the linker writes.
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) address: u64,
    /// Where it is in the file.
    pub(crate) offset: u64,
}

impl OutputSection<'_> {
    pub(crate) fn is_alloc(&self) -> bool {
        self.flags.contains(elf::SHF_ALLOC)
    }

    fn is_tls(&self) -> bool {
        self.flags.contains(elf::SHF_TLS)
    }

    pub(crate) fn has_bytes(&self) -> bool {
        self.sh_type != elf::SHT_NOBITS
    }

    fn group(&self) -> Group {
        Group::of(self.name, self.sh_type, self.flags)
    }

    pub(crate) fn end(&self) -> u64 {
        self.address + self.size
    }
}

/// A program header.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Segment {
    pub(crate) p_type: ProgramType,
    pub(crate) flags: ProgramFlags,
    pub(crate) offset: u64,
    pub(crate) address: u64,
    pub(crate) file_size: u64,
    pub(crate) memory_size: u64,
    pub(crate) align: u64,
}

/// The storage of each thread.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tls {
    pub(crate) start: u64,
    size: u64,
    align: u64,
}

/// Where a section of an object went.
#[derive(Clone, Debug)]
enum Destination {
    /// To an output section, at an offset.
    Output(usize, u64),
    /// Among the merged parts of several sections.
    Merged(usize, Pieces),
}

#[derive(Debug)]
pub(crate) struct Layout<'data, 'a> {
    machine: Machine,
    /// The sections: first the ones of the program, in the order of their addresses, and then the others.
    pub(crate) sections: Vec<OutputSection<'data>>,
    names: Map<&'data [u8], usize>,
    pub(crate) segments: Vec<Segment>,
    places: Places,
    pub(crate) merged: Vec<Merged<'data>>,
    pub(crate) frames: Vec<Placed>,
    pub(crate) tls: Tls,
    pub(crate) needs: &'a Needs,
    pub(crate) imports: Imports,
    /// The size of the part of the file that is loaded, with the headers.
    pub(crate) loaded: u64,
}

/// The output section and the offset of each part.
#[derive(Debug, Default)]
struct Places {
    /// For each object, the ones of its sections.
    inputs: Vec<Vec<Option<Destination>>>,
    /// The ones of the merged parts.
    merged: Vec<(usize, u64)>,
    /// The ones of the common symbols, by their global.
    spaces: Map<usize, (usize, u64)>,
}

/// Gathers the sections of the objects by their output section.
struct Builder<'data> {
    sections: Vec<OutputSection<'data>>,
    names: Map<&'data [u8], usize>,
    places: Places,
    merged: Vec<Merged<'data>>,
    merged_index: Map<(usize, bool, u64, u64), usize>,
}

impl<'data> Builder<'data> {
    fn new(program: &Program<'data>) -> Self {
        let inputs = program.objects.iter();
        let places = Places {
            inputs: inputs
                .map(|object| vec![None; object.sections.len()])
                .collect(),
            ..Places::default()
        };
        Self {
            sections: Vec::new(),
            names: Map::default(),
            places,
            merged: Vec::new(),
            merged_index: Map::default(),
        }
    }

    fn section(&mut self, name: &'data [u8], sh_type: SectionType, flags: SectionFlags) -> usize {
        let index = *self.names.entry(name).or_insert_with(|| {
            self.sections.push(OutputSection {
                name,
                sh_type,
                flags,
                align: 1,
                size: 0,
                chunks: Vec::new(),
                address: 0,
                offset: 0,
            });
            self.sections.len() - 1
        });
        let section = &mut self.sections[index];
        section.flags |= flags;
        if section.sh_type == elf::SHT_NOBITS {
            // A section with some bytes has them all.
            section.sh_type = sh_type;
        }
        index
    }

    /// Adds a section that the linker writes.
    fn own(
        &mut self,
        name: &'data [u8],
        sh_type: SectionType,
        flags: SectionFlags,
        align: u64,
        size: u64,
    ) {
        let index = self.section(name, sh_type, flags | elf::SHF_ALLOC);
        let section = &mut self.sections[index];
        section.align = align;
        section.size = size;
    }

    fn input(&mut self, object: usize, index: usize, section: &Section<'data>) {
        let name = sections::output_name(section.name);
        // Every thread variable without a value is in .tbss, and .data.rel.ro has the bytes of its zeros.
        let zeros = name == b".data.rel.ro" && section.sh_type == elf::SHT_NOBITS;
        let sh_type = if zeros {
            elf::SHT_PROGBITS
        } else {
            section.sh_type
        };
        let sh_type = if sh_type == elf::SHT_X86_64_UNWIND {
            elf::SHT_PROGBITS
        } else {
            sh_type
        };
        let kept = elf::SHF_ALLOC | elf::SHF_WRITE | elf::SHF_EXECINSTR | elf::SHF_TLS;
        let flags = SectionFlags(section.flags.0 & kept.0);
        let output = self.section(name, sh_type, flags);
        let mut chunk = Chunk {
            content: Content::Input {
                object,
                section: index,
            },
            offset: 0,
            size: section.size,
            align: section.align,
            priority: match sh_type {
                elf::SHT_INIT_ARRAY | elf::SHT_FINI_ARRAY => sections::priority(section.name),
                _ => 0,
            },
        };
        if section.is_merged() {
            let strings = section.is(elf::SHF_STRINGS);
            let key = (output, strings, section.entsize, section.align);
            let next = self.merged.len();
            let merged = *self.merged_index.entry(key).or_insert(next);
            let pieces = if let Some(merged) = self.merged.get_mut(merged) {
                merged.add(section)
            } else {
                chunk.content = Content::Merged(merged);
                self.sections[output].chunks.push(chunk);
                let mut merged = Merged::default();
                let pieces = merged.add(section);
                self.merged.push(merged);
                pieces
            };
            self.places.inputs[object][index] = Some(Destination::Merged(merged, pieces));
        } else {
            self.sections[output].chunks.push(chunk);
        }
    }

    fn common(&mut self, global: usize, size: u64, align: u64) {
        let output = self.section(b".bss", elf::SHT_NOBITS, elf::SHF_ALLOC | elf::SHF_WRITE);
        let content = Content::Space(global);
        self.sections[output].chunks.push(Chunk {
            content,
            offset: 0,
            size,
            align,
            priority: 0,
        });
    }

    /// Puts the sections in their order and gives each part its place.
    fn arrange(&mut self) {
        self.sections.sort_by_key(|section| {
            let rank = sections::rank(section.name, section.sh_type, section.flags);
            (!section.is_alloc(), rank)
        });
        self.names = self
            .sections
            .iter()
            .map(|section| section.name)
            .zip(0..)
            .collect();
        self.places.merged = vec![(0, 0); self.merged.len()];
        for (output, section) in self.sections.iter_mut().enumerate() {
            // The sorts keep the order of what has the same key.
            section.chunks.sort_by_key(|chunk| chunk.priority);
            for chunk in &mut section.chunks {
                if let Content::Merged(merged) = chunk.content {
                    chunk.size = self.merged[merged].data.len() as u64;
                }
                chunk.offset = section.size.next_multiple_of(chunk.align);
                section.size = chunk.offset + chunk.size;
                section.align = section.align.max(chunk.align);
                let place = (output, chunk.offset);
                match chunk.content {
                    Content::Input { object, section } => {
                        self.places.inputs[object][section] =
                            Some(Destination::Output(output, chunk.offset));
                    }
                    Content::Merged(merged) => self.places.merged[merged] = place,
                    Content::Space(global) => {
                        self.places.spaces.insert(global, place);
                    }
                }
            }
        }
    }
}

/// Decides the sections, their addresses and the segments.
pub(crate) fn layout<'data, 'a>(
    options: &Options<'data>,
    program: &Program<'data>,
    frames: &Frames,
    needs: &'a Needs,
) -> Result<Layout<'data, 'a>> {
    let mut builder = Builder::new(program);
    for (object, file) in program.objects.iter().enumerate() {
        for (index, section) in file.sections.iter().enumerate() {
            let wanted = section.is_alloc() || options.debug != Debug::Strip;
            if section.live && wanted && section.name != eh_frame::NAME {
                builder.input(object, index, section);
            }
        }
    }
    for (index, global) in program.globals.iter().enumerate() {
        if let Definition::Common { size, align } = global.definition {
            builder.common(index, size, align);
        }
    }
    let imports = dynamic::imports(program, &needs.imports);
    let (placed, frames_size) = eh_frame::place(program, frames)?;
    own_sections(&mut builder, options, program, needs, &imports);
    if frames_size > 0 {
        let header = eh_frame::header_size(&placed);
        builder.own(
            b".eh_frame_hdr",
            elf::SHT_PROGBITS,
            elf::SHF_ALLOC,
            4,
            header,
        );
        builder.own(
            eh_frame::NAME,
            elf::SHT_PROGBITS,
            elf::SHF_ALLOC,
            8,
            frames_size,
        );
    }
    builder.arrange();
    if let Some(&output) = builder.names.get(eh_frame::NAME) {
        // The startup objects of a C compiler register the unwind information of the whole program: for them the start of
        // their section is the start of all of it.
        for (object, file) in program.objects.iter().enumerate() {
            let named = file
                .sections
                .iter()
                .position(|section| section.name == eh_frame::NAME);
            if let Some(section) = named {
                builder.places.inputs[object][section] = Some(Destination::Output(output, 0));
            }
        }
    }
    let mut layout = Layout {
        machine: program.machine,
        sections: builder.sections,
        names: builder.names,
        segments: Vec::new(),
        places: builder.places,
        merged: builder.merged,
        frames: placed,
        tls: Tls::default(),
        needs,
        imports,
        loaded: 0,
    };
    layout.assign_addresses(program.machine.page_size());
    Ok(layout)
}

/// The sections that the linker writes, except the unwind information.
fn own_sections<'data>(
    builder: &mut Builder<'data>,
    options: &Options<'data>,
    program: &Program<'_>,
    needs: &Needs,
    imports: &Imports,
) {
    let read = elf::SHF_ALLOC;
    let write = elf::SHF_ALLOC | elf::SHF_WRITE;
    if !options.build_id.is_empty() {
        let size = (16 + options.build_id.len() as u64).next_multiple_of(4);
        builder.own(b".note.gnu.build-id", elf::SHT_NOTE, read, 4, size);
    }
    let words = needs.words.len()
        + needs
            .got
            .iter()
            .filter(|entry| is_relocated(program, **entry))
            .count();
    let entry = size_of::<Rela>() as u64;
    if let Some(interpreter) = options.interpreter {
        let size = interpreter.len() as u64 + 1;
        builder.own(b".interp", elf::SHT_PROGBITS, read, 1, size);
        for (name, sh_type, align, data) in [
            (&b".dynsym"[..], elf::SHT_DYNSYM, 8, &imports.dynsym),
            (b".gnu.hash", elf::SHT_GNU_HASH, 8, &imports.hash),
            (b".gnu.version", elf::SHT_GNU_VERSYM, 2, &imports.versym),
            (b".gnu.version_r", elf::SHT_GNU_VERNEED, 4, &imports.verneed),
            (b".dynstr", elf::SHT_STRTAB, 1, &imports.dynstr),
        ] {
            if !data.is_empty() {
                builder.own(name, sh_type, read, align, data.len() as u64);
            }
        }
    }
    if words > 0 {
        builder.own(b".rela.dyn", elf::SHT_RELA, read, 8, words as u64 * entry);
    }
    if !needs.plt.is_empty() {
        let size = needs.plt.len() as u64 * PLT_ENTRY_SIZE;
        builder.own(
            b".plt",
            elf::SHT_PROGBITS,
            read | elf::SHF_EXECINSTR,
            16,
            size,
        );
    }
    // The section exists always: _GLOBAL_OFFSET_TABLE_ is its start.
    builder.own(
        b".got",
        elf::SHT_PROGBITS,
        write,
        8,
        needs.got.len() as u64 * WORD_SIZE,
    );
    builder.own(b".dynamic", elf::SHT_DYNAMIC, write, 8, 0);
}

/// The program completes this entry of the GOT when it starts.
pub(crate) fn is_relocated(program: &Program<'_>, (id, value): (SymbolId, GotValue)) -> bool {
    let definition = program.definition(id).unwrap_or(Definition::Undefined);
    match value {
        GotValue::Address => !is_absolute(definition),
        // The storage of the executable is always at the same distance from the thread pointer.
        GotValue::ThreadOffset => matches!(definition, Definition::Shared { .. }),
    }
}

impl<'data> Layout<'data, '_> {
    /// An output section.
    /// The bytes of each section and those that each object has in the memory of the program.
    pub(crate) fn sizes(&self, program: &Program<'_>) -> Sizes {
        let loaded = || {
            self.sections
                .iter()
                .filter(|section| section.is_alloc() && section.has_bytes())
        };
        let mut objects: Vec<(String, u64)> = program
            .objects
            .iter()
            .map(|object| (object.name.clone(), 0))
            .collect();
        for chunk in loaded().flat_map(|section| &section.chunks) {
            if let Content::Input { object, .. } = chunk.content {
                objects[object].1 += chunk.size;
            }
        }
        objects.retain(|object| object.1 > 0);
        let sections = loaded().map(|section| (text(section.name).into_owned(), section.size));
        Sizes {
            sections: sections.collect(),
            objects,
        }
    }

    pub(crate) fn section(&self, name: &[u8]) -> Option<&OutputSection<'data>> {
        self.names.get(name).map(|&index| &self.sections[index])
    }

    pub(crate) fn section_index(&self, name: &[u8]) -> Option<usize> {
        self.names.get(name).copied()
    }

    /// The part of a section of an object, with the offset in it.
    pub(crate) fn place(&self, object: usize, section: usize, offset: u64) -> Option<(usize, u64)> {
        match self.places.inputs[object][section].as_ref()? {
            Destination::Output(output, start) => Some((*output, start.wrapping_add(offset))),
            Destination::Merged(merged, pieces) => {
                let (output, start) = self.places.merged[*merged];
                Some((output, start.wrapping_add(pieces.map(offset))))
            }
        }
    }

    /// The address of a symbol plus its addend, `None` for one without address: of a shared library, or in a section that
    /// is not in the output.
    pub(crate) fn address(
        &self,
        definition: Definition<'_>,
        sym: &Sym,
        addend: i64,
        id: usize,
    ) -> Option<u64> {
        let of =
            |(output, offset): (usize, u64)| self.sections[output].address.wrapping_add(offset);
        let addend = addend.cast_unsigned();
        let base = match definition {
            Definition::Undefined => 0,
            Definition::Absolute(value) => value,
            Definition::Section {
                object,
                section,
                value,
            } => {
                // The addend of a section symbol chooses one of the merged parts.
                if sym.st_type() == elf::STT_SECTION {
                    return self
                        .place(object, section, value.wrapping_add(addend))
                        .map(of);
                }
                of(self.place(object, section, value)?)
            }
            Definition::Common { .. } => of(*self.places.spaces.get(&id)?),
            Definition::Shared { .. } => return None,
            Definition::Boundary(boundary) => self.boundary(boundary),
        };
        Some(base.wrapping_add(addend))
    }

    fn boundary(&self, boundary: Boundary<'_>) -> u64 {
        let last = |wanted: &dyn Fn(&OutputSection<'_>) -> bool| {
            let sections = self
                .sections
                .iter()
                .filter(|section| section.is_alloc() && wanted(section));
            sections.map(OutputSection::end).max().unwrap_or_default()
        };
        match boundary {
            Boundary::ImageStart => 0,
            Boundary::ImageEnd => last(&|_| true),
            Boundary::CodeEnd => last(&|section| section.group() == Group::Code),
            Boundary::DataEnd => last(&|section| section.has_bytes()),
            Boundary::Start(name) => self.section(name).map_or(0, |section| section.address),
            Boundary::End(name) => self.section(name).map_or(0, OutputSection::end),
        }
    }

    /// The distance from the thread pointer to an address of the storage of the thread.
    pub(crate) fn tp_offset(&self, address: u64) -> u64 {
        let Tls { start, size, align } = self.tls;
        self.machine.tp_offset(address, start, size, align)
    }

    /// The number of program headers: the ones of [`Self::add_segments`].
    fn segment_count(&self) -> u64 {
        let groups = Group::ALL
            .iter()
            // The first one always exists: it has the headers.
            .filter(|&&group| group == Group::ReadOnly || self.group(group).next().is_some())
            .count();
        let optional = [
            self.section(b".interp").is_some(),
            self.notes().next().is_some(),
            self.section(b".eh_frame_hdr").is_some(),
            self.sections
                .iter()
                .any(|section| section.is_alloc() && section.is_tls()),
        ];
        // The headers themselves, .dynamic, the relocated data and the stack.
        4 + groups as u64 + optional.iter().filter(|&&present| present).count() as u64
    }

    fn group(&self, group: Group) -> impl Iterator<Item = &OutputSection<'data>> {
        self.sections
            .iter()
            .filter(move |section| section.is_alloc() && section.group() == group)
    }

    fn notes(&self) -> impl Iterator<Item = &OutputSection<'data>> {
        self.sections
            .iter()
            .filter(|section| section.is_alloc() && section.sh_type == elf::SHT_NOTE)
    }

    fn assign_addresses(&mut self, page: u64) {
        let dynamic = dynamic::entries(self).len() as u64 * 2 * WORD_SIZE;
        if let Some(index) = self.section_index(b".dynamic") {
            self.sections[index].size = dynamic;
        }
        let tls = self
            .sections
            .iter()
            .filter(|section| section.is_alloc() && section.is_tls());
        let tls_align = tls.map(|section| section.align).max().unwrap_or(1);
        if let Some(first) = self
            .sections
            .iter_mut()
            .find(|section| section.is_alloc() && section.is_tls())
        {
            first.align = tls_align;
        }
        let mut offset = HEADER_SIZE + SEGMENT_SIZE * self.segment_count();
        let mut address = offset;
        let mut loads = Vec::new();
        for group in Group::ALL {
            let members = self
                .sections
                .iter_mut()
                .filter(|section| section.is_alloc() && section.group() == group);
            let members: Vec<_> = members.collect();
            let align = members
                .iter()
                .map(|section| section.align)
                .fold(page, u64::max);
            let is_first = group == Group::ReadOnly;
            if members.is_empty() && !is_first {
                continue;
            }
            if !is_first {
                // A new page of memory for the next bytes of the file.
                address = address.next_multiple_of(align) + offset % align;
            }
            let (start, start_offset) = if is_first { (0, 0) } else { (address, offset) };
            for section in members {
                address = address.next_multiple_of(section.align);
                section.address = address;
                section.offset = offset;
                if section.has_bytes() {
                    section.offset = start_offset + (address - start);
                    offset = section.offset + section.size;
                } else if section.is_tls() {
                    // Each thread has its own: it takes no memory here.
                    continue;
                }
                address += section.size;
            }
            loads.push(Segment {
                p_type: elf::PT_LOAD,
                flags: group.flags(),
                offset: start_offset,
                address: start,
                file_size: offset - start_offset,
                memory_size: address - start,
                align,
            });
        }
        self.loaded = offset;
        self.add_tls(tls_align);
        self.add_segments(loads, page);
    }

    fn add_tls(&mut self, align: u64) {
        let mut tls = self
            .sections
            .iter()
            .filter(|section| section.is_alloc() && section.is_tls());
        if let Some(first) = tls.next() {
            let last = tls.next_back().unwrap_or(first);
            self.tls = Tls {
                start: first.address,
                size: last.end() - first.address,
                align,
            };
        }
    }

    fn add_segments(&mut self, mut loads: Vec<Segment>, page: u64) {
        let of = |p_type, flags, first: &OutputSection<'_>, last: &OutputSection<'_>| Segment {
            p_type,
            flags,
            offset: first.offset,
            address: first.address,
            file_size: last.end() - first.address,
            memory_size: last.end() - first.address,
            align: first.align,
        };
        let headers = Segment {
            p_type: elf::PT_PHDR,
            flags: elf::PF_R,
            offset: HEADER_SIZE,
            address: HEADER_SIZE,
            file_size: SEGMENT_SIZE * self.segment_count(),
            memory_size: SEGMENT_SIZE * self.segment_count(),
            align: 8,
        };
        let mut segments = vec![headers];
        if let Some(interpreter) = self.section(b".interp") {
            segments.push(of(elf::PT_INTERP, elf::PF_R, interpreter, interpreter));
        }
        let relocated = Group::Relocated.flags();
        let dynamic = self
            .section(b".dynamic")
            .map(|dynamic| of(elf::PT_DYNAMIC, relocated, dynamic, dynamic));
        let mut read_only = None;
        for load in &mut loads {
            // The segment of the relocated data, the only one with .dynamic, fills its last page: the protection of the
            // memory works by pages.
            if dynamic.is_some_and(|dynamic| {
                dynamic.address.wrapping_sub(load.address) < load.memory_size
            }) {
                load.memory_size =
                    (load.address + load.memory_size).next_multiple_of(page) - load.address;
                read_only = Some(Segment {
                    p_type: elf::PT_GNU_RELRO,
                    flags: elf::PF_R,
                    align: 1,
                    ..*load
                });
            }
        }
        segments.extend(loads);
        segments.extend(dynamic);
        if let (Some(first), Some(last)) = (self.notes().next(), self.notes().last()) {
            segments.push(of(elf::PT_NOTE, elf::PF_R, first, last));
        }
        if let Some(header) = self.section(b".eh_frame_hdr") {
            segments.push(of(elf::PT_GNU_EH_FRAME, elf::PF_R, header, header));
        }
        let mut tls = self
            .sections
            .iter()
            .filter(|section| section.is_alloc() && section.is_tls());
        if let Some(first) = tls.next() {
            let file_size = if first.has_bytes() { first.size } else { 0 };
            let Tls { size, align, .. } = self.tls;
            let segment = of(elf::PT_TLS, elf::PF_R, first, first);
            segments.push(Segment {
                file_size,
                memory_size: size,
                align,
                ..segment
            });
        }
        segments.extend(read_only);
        segments.push(Segment {
            p_type: elf::PT_GNU_STACK,
            flags: elf::PF_R | elf::PF_W,
            offset: 0,
            address: 0,
            file_size: 0,
            memory_size: 0,
            align: 0,
        });
        debug_assert_eq!(segments.len() as u64, self.segment_count());
        self.segments = segments;
    }
}
