//! Which definition each symbol has, and which members of the archives are linked.

use std::collections::VecDeque;

use rt_fast_hash::{Map, Set};
use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::archive::{ArchiveFile, ArchiveOffset};
use rt_object::read::elf::{ElfFile, Sym};

use crate::input::{self, Library, Object, SharedSymbol};
use crate::machine::Machine;
use crate::{Error, Input, Options, Result, text};

/// An address of the layout with a name for the C library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Boundary<'data> {
    ImageStart,
    ImageEnd,
    CodeEnd,
    DataEnd,
    /// The first and the last byte of an output section, both 0 when it does not exist.
    Start(&'data [u8]),
    End(&'data [u8]),
}

impl<'data> Boundary<'data> {
    fn of(name: &'data [u8]) -> Option<Self> {
        Some(match name {
            b"__ehdr_start" | b"__executable_start" | b"__dso_handle" => Self::ImageStart,
            b"_end" | b"end" => Self::ImageEnd,
            b"_etext" | b"etext" => Self::CodeEnd,
            b"_edata" | b"edata" | b"__bss_start" => Self::DataEnd,
            b"_DYNAMIC" => Self::Start(b".dynamic"),
            b"_GLOBAL_OFFSET_TABLE_" => Self::Start(b".got"),
            b"__GNU_EH_FRAME_HDR" => Self::Start(b".eh_frame_hdr"),
            b"__preinit_array_start" => Self::Start(b".preinit_array"),
            b"__preinit_array_end" => Self::End(b".preinit_array"),
            b"__init_array_start" => Self::Start(b".init_array"),
            b"__init_array_end" => Self::End(b".init_array"),
            b"__fini_array_start" => Self::Start(b".fini_array"),
            b"__fini_array_end" => Self::End(b".fini_array"),
            _ => {
                if let Some(section) = name.strip_prefix(b"__start_") {
                    Self::Start(section)
                } else {
                    Self::End(name.strip_prefix(b"__stop_")?)
                }
            }
        })
    }
}

/// What a symbol is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Definition<'data> {
    Undefined,
    Section {
        object: usize,
        section: usize,
        value: u64,
    },
    Absolute(u64),
    /// Space without a value, reserved by the linker.
    Common {
        size: u64,
        align: u64,
    },
    /// In a shared library.
    Shared {
        library: usize,
    },
    Boundary(Boundary<'data>),
}

/// A symbol that several files share.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Global<'data> {
    pub(crate) name: &'data [u8],
    pub(crate) definition: Definition<'data>,
    /// The entry of its definition.
    pub(crate) sym: Sym,
    /// The object of its definition.
    object: usize,
    scope: Scope,
    /// An object uses it and does not accept that nothing defines it.
    pub(crate) required: bool,
}

/// Who shares a name: every file, or the members of the archive at a position that keeps its symbols for itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Scope {
    Program,
    Archive(usize),
}

/// A symbol of the link: one of an object only, or a shared one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SymbolId {
    Local { object: usize, index: usize },
    Global(usize),
}

/// A symbol as an object sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Symbol<'data> {
    pub(crate) id: SymbolId,
    pub(crate) definition: Definition<'data>,
    pub(crate) sym: Sym,
}

/// What a symbol of an object is in the link.
#[derive(Clone, Copy, Debug)]
enum Link {
    Global(usize),
    /// Only of the object, in one of its sections.
    Section {
        section: usize,
        value: u64,
    },
    /// Only of the object, and its entry says the rest.
    Other,
}

/// The files of the link and their symbols.
#[derive(Debug)]
pub(crate) struct Program<'data> {
    pub(crate) machine: Machine,
    pub(crate) objects: Vec<Object<'data>>,
    pub(crate) libraries: Vec<Library<'data>>,
    pub(crate) globals: Vec<Global<'data>>,
    /// For each object, what each of its symbols is.
    links: Vec<Vec<Link>>,
    names: Map<(Scope, &'data [u8]), usize>,
}

impl<'data> Program<'data> {
    /// A symbol of an object.
    pub(crate) fn symbol(&self, object: usize, index: usize) -> Result<Symbol<'data>> {
        let id = SymbolId::Local { object, index };
        match self.links[object].get(index) {
            Some(&Link::Global(global)) => {
                let Global {
                    definition, sym, ..
                } = self.globals[global];
                Ok(Symbol {
                    id: SymbolId::Global(global),
                    definition,
                    sym,
                })
            }
            Some(&Link::Section { section, value }) => Ok(Symbol {
                id,
                definition: Definition::Section {
                    object,
                    section,
                    value,
                },
                sym: self.objects[object].symbol(index)?,
            }),
            _ => {
                let sym = self.objects[object].symbol(index)?;
                Ok(Symbol {
                    id,
                    definition: definition(&self.objects[object], object, &sym, index)?,
                    sym,
                })
            }
        }
    }

    /// Where a symbol of an object is defined, without its entry.
    pub(crate) fn target(&self, object: usize, index: usize) -> Result<Definition<'data>> {
        match self.links[object].get(index) {
            Some(&Link::Global(global)) => Ok(self.globals[global].definition),
            Some(&Link::Section { section, value }) => Ok(Definition::Section {
                object,
                section,
                value,
            }),
            _ => Ok(self.symbol(object, index)?.definition),
        }
    }

    pub(crate) fn global(&self, name: &[u8]) -> Option<&Global<'data>> {
        self.names
            .get(&(Scope::Program, name))
            .map(|&index| &self.globals[index])
    }

    pub(crate) fn definition(&self, id: SymbolId) -> Result<Definition<'data>> {
        match id {
            SymbolId::Global(index) => Ok(self.globals[index].definition),
            SymbolId::Local { object, index } => self.target(object, index),
        }
    }

    /// The name of a symbol for a message.
    pub(crate) fn name(&self, id: SymbolId) -> String {
        let name = match id {
            SymbolId::Global(index) => self.globals[index].name,
            SymbolId::Local { object, index } => {
                let object = &self.objects[object];
                let name = object
                    .symbol(index)
                    .and_then(|sym| object.symbol_name(&sym));
                name.unwrap_or_default()
            }
        };
        if name.is_empty() {
            "a section".into()
        } else {
            text(name).into_owned()
        }
    }

    /// The entry of a symbol in its shared library.
    pub(crate) fn shared(&self, global: usize) -> Option<(usize, SharedSymbol<'data>)> {
        let Global {
            name,
            definition: Definition::Shared { library },
            ..
        } = self.globals[global]
        else {
            return None;
        };
        self.libraries[library]
            .symbols
            .get(name)
            .map(|&symbol| (library, symbol))
    }
}

/// What the entry of a symbol says.
fn definition<'data>(
    file: &Object<'_>,
    object: usize,
    sym: &Sym,
    index: usize,
) -> Result<Definition<'data>> {
    let value = sym.st_value.get(LE);
    Ok(match sym.st_shndx.get(LE) {
        elf::SHN_UNDEF => Definition::Undefined,
        elf::SHN_ABS => Definition::Absolute(value),
        section if input::is_common(section) => {
            let size = sym.st_size.get(LE);
            if size > input::MAX_SIZE || value > input::MAX_SIZE {
                return Err(Error::of(
                    &file.name,
                    "a symbol without a value is too large",
                ));
            }
            Definition::Common {
                size,
                align: value.max(1),
            }
        }
        _ => match file.symbol_section(sym, index)? {
            Some(section) => Definition::Section {
                object,
                section,
                value,
            },
            None => {
                return Err(Error::of(
                    &file.name,
                    "a symbol in an unknown special section",
                ));
            }
        },
    })
}

/// How much a definition counts against another one of the same name.
fn strength(definition: Definition<'_>, sym: &Sym) -> u8 {
    match definition {
        Definition::Undefined => 0,
        _ if sym.st_bind() == elf::STB_WEAK => 1,
        Definition::Common { .. } => 2,
        _ => 3,
    }
}

/// Where a symbol can be taken from: the position of the input and the member.
#[derive(Clone, Copy, Debug)]
struct Member {
    archive: usize,
    offset: ArchiveOffset,
}

struct Resolver<'data> {
    machine: Option<Machine>,
    objects: Vec<Object<'data>>,
    libraries: Vec<Library<'data>>,
    globals: Vec<Global<'data>>,
    links: Vec<Vec<Link>>,
    names: Map<(Scope, &'data [u8]), usize>,
    groups: Set<(Scope, &'data [u8])>,
    /// The archives by the position of their input.
    archives: Map<usize, (&'data str, ArchiveFile<'data>, Scope)>,
    members: Map<(Scope, &'data [u8]), Member>,
    extracted: Set<(usize, u64)>,
    /// The library of a symbol and the position of its input.
    shared: Map<&'data [u8], (usize, usize)>,
    /// The symbols to look for in the archives.
    pending: VecDeque<usize>,
}

/// Reads the inputs and gives a definition to each symbol.
pub(crate) fn resolve<'data>(
    options: &Options<'_>,
    inputs: &[Input<'data>],
) -> Result<Program<'data>> {
    let mut resolver = Resolver {
        machine: None,
        objects: Vec::new(),
        libraries: Vec::new(),
        globals: Vec::new(),
        links: Vec::new(),
        names: Map::default(),
        groups: Set::default(),
        archives: Map::default(),
        members: Map::default(),
        extracted: Set::default(),
        shared: Map::default(),
        pending: VecDeque::new(),
    };
    let start = resolver.intern(Scope::Program, b"_start");
    resolver.require(start);
    for (position, input) in inputs.iter().enumerate() {
        resolver.add(position, input, options.interpreter.is_some())?;
    }
    resolver.extract()?;
    resolver.finish();
    let machine = resolver
        .machine
        .ok_or_else(|| Error::new("there is no object to link"))?;
    Ok(Program {
        machine,
        objects: resolver.objects,
        libraries: resolver.libraries,
        globals: resolver.globals,
        links: resolver.links,
        names: resolver.names,
    })
}

impl<'data> Resolver<'data> {
    fn intern(&mut self, scope: Scope, name: &'data [u8]) -> usize {
        *self.names.entry((scope, name)).or_insert_with(|| {
            self.globals.push(Global {
                name,
                definition: Definition::Undefined,
                sym: Sym::default(),
                object: 0,
                scope,
                required: false,
            });
            self.globals.len() - 1
        })
    }

    fn require(&mut self, global: usize) {
        let global_symbol = &mut self.globals[global];
        if !global_symbol.required {
            global_symbol.required = true;
            self.pending.push_back(global);
        }
    }

    fn add(&mut self, position: usize, input: &Input<'data>, dynamic: bool) -> Result<()> {
        let Input {
            name,
            data,
            exports,
        } = *input;
        if data.starts_with(&rt_object::archive::MAGIC)
            || data.starts_with(&rt_object::archive::THIN_MAGIC)
        {
            return self.add_archive(position, name, data, exports);
        }
        let file = self.elf(name, data)?;
        match file.header().e_type.get(LE) {
            elf::ET_REL => self.add_object(name.to_owned(), &file, Scope::Program),
            elf::ET_DYN if dynamic => self.add_library(position, name, &file),
            elf::ET_DYN => Err(Error::of(
                name,
                "a static executable cannot use a shared library",
            )),
            _ => Err(Error::of(name, "it is neither an object nor a library")),
        }
    }

    /// Reads the headers and checks the machine, which is the one of the first file.
    fn elf(&mut self, name: &str, data: &'data [u8]) -> Result<ElfFile<'data>> {
        let file = ElfFile::parse(data).map_err(|error| Error::of(name, error))?;
        let machine = Machine::new(file.header().e_machine.get(LE))
            .ok_or_else(|| Error::of(name, "it is for an unsupported machine"))?;
        if *self.machine.get_or_insert(machine) != machine {
            return Err(Error::of(
                name,
                "it is for another machine than the first input",
            ));
        }
        Ok(file)
    }

    fn add_archive(
        &mut self,
        position: usize,
        name: &'data str,
        data: &'data [u8],
        exports: Option<&str>,
    ) -> Result<()> {
        let error = |error| Error::of(name, error);
        let archive = ArchiveFile::parse(data).map_err(error)?;
        let symbols = archive.symbols();
        if symbols.is_none() && archive.members().next().is_some() {
            return Err(Error::of(name, "the archive has no table of symbols"));
        }
        for symbol in symbols.into_iter().flatten() {
            let symbol = symbol.map_err(error)?;
            let member = Member {
                archive: position,
                offset: symbol.offset(),
            };
            let is_seen = exports.is_none_or(|start| symbol.name().starts_with(start.as_bytes()));
            let scope = if is_seen {
                Scope::Program
            } else {
                Scope::Archive(position)
            };
            self.members.entry((scope, symbol.name())).or_insert(member);
        }
        let scope = exports.map_or(Scope::Program, |_| Scope::Archive(position));
        self.archives.insert(position, (name, archive, scope));
        Ok(())
    }

    fn add_library(
        &mut self,
        position: usize,
        name: &'data str,
        file: &ElfFile<'data>,
    ) -> Result<()> {
        let library = Library::parse(name, file)?;
        for symbol in library.symbols.keys() {
            self.shared
                .entry(symbol)
                .or_insert((position, self.libraries.len()));
        }
        self.libraries.push(library);
        Ok(())
    }

    fn add_object(&mut self, name: String, file: &ElfFile<'data>, scope: Scope) -> Result<()> {
        let mut object = Object::parse(name, file)?;
        for (group, sections) in std::mem::take(&mut object.groups) {
            if self.groups.insert((scope, group)) {
                continue;
            }
            for section in sections {
                let section = object.sections.get_mut(section);
                section
                    .ok_or_else(|| Error::of(&object.name, "a group of no section"))?
                    .discarded = true;
            }
        }
        input::check(&object)?;
        let index = self.objects.len();
        self.objects.push(object);
        self.add_symbols(index, scope)
    }

    fn add_symbols(&mut self, object: usize, scope: Scope) -> Result<()> {
        let symbols = self.objects[object].symbols;
        let mut links = vec![Link::Other; symbols.len()];
        for (index, sym) in symbols.enumerate().skip(1) {
            let file = &self.objects[object];
            if sym.st_bind() == elf::STB_LOCAL {
                // What is wrong in a symbol that nothing uses is no problem.
                if let Ok(Definition::Section { section, value, .. }) =
                    definition(file, object, &sym, index.0)
                {
                    links[index.0] = Link::Section { section, value };
                }
                continue;
            }
            let name = file.symbol_name(&sym)?;
            let definition = definition(file, object, &sym, index.0)?;
            // The symbols of a repeated group are the ones of the first.
            let discarded = matches!(definition, Definition::Section { section, .. }
                if file.sections[section].discarded);
            // What the archive does not define is of the program.
            let is_own = self.members.contains_key(&(scope, name));
            let global = self.intern(if is_own { scope } else { Scope::Program }, name);
            links[index.0] = Link::Global(global);
            if discarded {
                continue;
            }
            if definition != Definition::Undefined {
                self.define(global, object, definition, sym)?;
            } else if sym.st_bind() != elf::STB_WEAK {
                self.require(global);
            }
        }
        self.links.push(links);
        Ok(())
    }

    fn define(
        &mut self,
        global: usize,
        object: usize,
        definition: Definition<'data>,
        sym: Sym,
    ) -> Result<()> {
        let old = &mut self.globals[global];
        let (before, now) = (
            strength(old.definition, &old.sym),
            strength(definition, &sym),
        );
        if let (
            Definition::Common {
                size: old_size,
                align: old_align,
            },
            Definition::Common { size, align },
        ) = (old.definition, definition)
        {
            // The largest one, with the strictest alignment.
            old.definition = Definition::Common {
                size: size.max(old_size),
                align: align.max(old_align),
            };
        } else if before == 3 && now == 3 {
            let first = &self.objects[old.object].name;
            let message = format!("{} is already defined in {first}", text(old.name));
            return Err(Error::of(&self.objects[object].name, message));
        } else if now > before {
            *old = Global {
                definition,
                sym,
                object,
                ..*old
            };
        }
        Ok(())
    }

    /// Links the members that define what is missing, until nothing in the archives is.
    fn extract(&mut self) -> Result<()> {
        while let Some(global) = self.pending.pop_front() {
            let Global {
                name,
                definition,
                scope,
                ..
            } = self.globals[global];
            let (Definition::Undefined, Some(&member)) =
                (definition, self.members.get(&(scope, name)))
            else {
                continue;
            };
            // The first input that has the symbol gives it.
            let shared = self.shared.get(name);
            if shared
                .is_some_and(|(position, _)| scope == Scope::Program && *position < member.archive)
                || !self.extracted.insert((member.archive, member.offset.0))
            {
                continue;
            }
            let (archive, file, scope) = self.archives[&member.archive];
            let member = file
                .member(member.offset)
                .map_err(|error| Error::of(archive, error))?;
            let name = format!("{archive}({})", text(member.name()));
            let file = self.elf(&name, member.data())?;
            self.add_object(name, &file, scope)?;
        }
        Ok(())
    }

    /// Gives the symbols that no object defines to the linker and to the shared libraries.
    fn finish(&mut self) {
        for global in &mut self.globals {
            if global.definition != Definition::Undefined || global.scope != Scope::Program {
                continue;
            }
            if let Some(boundary) = Boundary::of(global.name) {
                global.definition = Definition::Boundary(boundary);
            } else if let Some(&(_, library)) = self.shared.get(global.name) {
                global.definition = Definition::Shared { library };
                if let Some(symbol) = self.libraries[library].symbols.get(global.name) {
                    global.sym = symbol.sym;
                }
            }
        }
    }
}
