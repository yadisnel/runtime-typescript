//! What the dynamic loader reads: the symbols of the shared libraries that the program uses, with their versions.

use std::collections::BTreeSet;

use rt_fast_hash::Map;
use rt_object::LittleEndian as LE;
use rt_object::elf::{self, DynamicTag, SymbolBind, SymbolInfo};
use rt_object::endian::{U16, U32};
use rt_object::pod::Pod;
use rt_object::read::elf::{Rela, Sym};

use crate::layout::Layout;
use crate::resolve::Program;

/// Adds the bytes of a structure.
pub(crate) fn put(out: &mut Vec<u8>, value: &impl Pod) {
    value.write_to(&mut |bytes| out.extend_from_slice(bytes));
}

/// A table of strings that starts with the empty one.
#[derive(Debug)]
pub(crate) struct Strings(pub(crate) Vec<u8>);

impl Default for Strings {
    fn default() -> Self {
        Self(vec![0])
    }
}

impl Strings {
    pub(crate) fn add(&mut self, string: &[u8]) -> u32 {
        if string.is_empty() {
            return 0;
        }
        let offset = self.0.len() as u32;
        self.0.extend_from_slice(string);
        self.0.push(0);
        offset
    }
}

/// The contents of the sections for the loader. None of them has an address, so they are ready before the layout.
#[derive(Debug, Default)]
pub(crate) struct Imports {
    pub(crate) dynsym: Vec<u8>,
    pub(crate) dynstr: Vec<u8>,
    pub(crate) hash: Vec<u8>,
    pub(crate) versym: Vec<u8>,
    pub(crate) verneed: Vec<u8>,
    /// The number of libraries in `verneed`.
    pub(crate) verneed_count: u32,
    /// The names of the libraries in `dynstr`.
    pub(crate) needed: Vec<u32>,
    /// The entry of each global in `dynsym`.
    pub(crate) index: Map<usize, u32>,
}

/// The versions of a library that the program needs, with their index in `versym`.
#[derive(Debug, Default)]
struct Versions<'data>(Vec<(&'data [u8], u32, u16)>);

pub(crate) fn imports(program: &Program<'_>, used: &BTreeSet<usize>) -> Imports {
    let mut imports = Imports::default();
    let mut strings = Strings::default();
    let mut versions: Vec<Option<Versions<'_>>> = Vec::new();
    versions.resize_with(program.libraries.len(), || None);
    let mut next_version = elf::VER_NDX_GLOBAL.0 + 1;
    put(&mut imports.dynsym, &Sym::default());
    put(
        &mut imports.versym,
        &U16::<LE, u16>::new(LE, elf::VER_NDX_LOCAL.0),
    );
    for (&global, position) in used.iter().zip(1..) {
        let Some((library, symbol)) = program.shared(global) else {
            continue;
        };
        let name = program.globals[global].name;
        let bind = if program.globals[global].required {
            elf::STB_GLOBAL
        } else {
            elf::STB_WEAK
        };
        put(
            &mut imports.dynsym,
            &undefined(strings.add(name), bind, symbol.sym),
        );
        imports.index.insert(global, position);
        let versions = versions[library].get_or_insert_default();
        let index = match symbol.version {
            None => elf::VER_NDX_GLOBAL.0,
            Some((name, hash)) => {
                let known = versions.0.iter().find(|version| version.0 == name);
                let index = known.map_or(next_version, |version| version.2);
                if index == next_version {
                    versions.0.push((name, hash, index));
                    next_version += 1;
                }
                index
            }
        };
        put(&mut imports.versym, &U16::<LE, u16>::new(LE, index));
    }
    let used: Vec<_> = program
        .libraries
        .iter()
        .zip(&versions)
        // A library that gives no symbol is not needed.
        .filter_map(|(library, versions)| {
            versions
                .as_ref()
                .map(|versions| (strings.add(library.soname), versions))
        })
        .collect();
    imports.needed = used.iter().map(|(name, _)| *name).collect();
    imports.write_versions(&used, &mut strings);
    imports.hash = empty_hash(imports.versym.len() as u32 / 2);
    imports.dynstr = strings.0;
    imports
}

impl Imports {
    fn write_versions(&mut self, libraries: &[(u32, &Versions<'_>)], strings: &mut Strings) {
        const AUX: u32 = size_of::<elf::Vernaux<LE>>() as u32;
        const NEED: u32 = size_of::<elf::Verneed<LE>>() as u32;
        let libraries: Vec<_> = libraries
            .iter()
            .filter(|(_, versions)| !versions.0.is_empty())
            .collect();
        self.verneed_count = libraries.len() as u32;
        for (position, (file, Versions(versions))) in libraries.iter().enumerate() {
            let count = versions.len() as u32;
            let last = position + 1 == libraries.len();
            let need = elf::Verneed {
                vn_version: U16::new(LE, elf::VER_NEED_CURRENT),
                vn_cnt: U16::new(LE, count as u16),
                vn_file: U32::new(LE, *file),
                vn_aux: U32::new(LE, NEED),
                vn_next: U32::new(LE, if last { 0 } else { NEED + count * AUX }),
            };
            put(&mut self.verneed, &need);
            for (&(name, hash, index), number) in versions.iter().zip(1..) {
                let aux = elf::Vernaux {
                    vna_hash: U32::new(LE, hash),
                    vna_flags: U16::new(LE, elf::VersionFlags(0)),
                    vna_other: U16::new(LE, elf::VersionIndex(index)),
                    vna_name: U32::new(LE, strings.add(name)),
                    vna_next: U32::new(LE, if number == count { 0 } else { AUX }),
                };
                put(&mut self.verneed, &aux);
            }
        }
    }
}

/// The entry of a symbol that a library defines.
fn undefined(name: u32, bind: SymbolBind, shared: Sym) -> Sym {
    Sym {
        st_name: U32::new(LE, name),
        st_info: SymbolInfo::new(bind, shared.st_type()),
        ..Sym::default()
    }
}

/// A `.gnu.hash` that says that the executable gives no symbol to its libraries: one empty bucket and an empty filter.
fn empty_hash(symbols: u32) -> Vec<u8> {
    let words = [1, symbols, 1, 0, 0, 0, 0];
    words
        .iter()
        .flat_map(|word: &u32| word.to_le_bytes())
        .collect()
}

/// The entries of `.dynamic`, with the one that ends it. Their number does not depend on the addresses.
pub(crate) fn entries(layout: &Layout<'_, '_>) -> Vec<(DynamicTag, u64)> {
    let imports = &layout.imports;
    let is_dynamic = layout.section(b".interp").is_some();
    let mut entries = Vec::new();
    if is_dynamic {
        entries.extend(
            imports
                .needed
                .iter()
                .map(|&name| (elf::DT_NEEDED, u64::from(name))),
        );
        // The C library runs the code of these sections.
        for (name, tag) in [(&b".init"[..], elf::DT_INIT), (b".fini", elf::DT_FINI)] {
            entries.extend(layout.section(name).map(|section| (tag, section.address)));
        }
        for (name, address, size) in [
            (
                &b".preinit_array"[..],
                elf::DT_PREINIT_ARRAY,
                elf::DT_PREINIT_ARRAYSZ,
            ),
            (b".init_array", elf::DT_INIT_ARRAY, elf::DT_INIT_ARRAYSZ),
            (b".fini_array", elf::DT_FINI_ARRAY, elf::DT_FINI_ARRAYSZ),
        ] {
            if let Some(section) = layout.section(name) {
                entries.extend([(address, section.address), (size, section.size)]);
            }
        }
        for (name, tag) in [
            (&b".gnu.hash"[..], elf::DT_GNU_HASH),
            (b".dynstr", elf::DT_STRTAB),
            (b".dynsym", elf::DT_SYMTAB),
            (b".gnu.version", elf::DT_VERSYM),
            (b".gnu.version_r", elf::DT_VERNEED),
        ] {
            entries.extend(layout.section(name).map(|section| (tag, section.address)));
        }
        entries.extend([
            (elf::DT_STRSZ, imports.dynstr.len() as u64),
            (elf::DT_SYMENT, size_of::<Sym>() as u64),
            (elf::DT_VERNEEDNUM, u64::from(imports.verneed_count)),
            // The loader writes here what a debugger reads.
            (elf::DT_DEBUG, 0),
        ]);
    }
    if let Some(section) = layout.section(b".rela.dyn") {
        entries.extend([
            (elf::DT_RELA, section.address),
            (elf::DT_RELASZ, section.size),
            (elf::DT_RELAENT, size_of::<Rela>() as u64),
        ]);
    }
    entries.extend([
        (elf::DT_FLAGS, elf::DF_BIND_NOW.0),
        (elf::DT_FLAGS_1, (elf::DF_1_NOW | elf::DF_1_PIE).0),
        (elf::DT_NULL, 0),
    ]);
    entries
}
