//! What the files of a link look for in the others (052 FR-004). A release build makes the runtime part of the program, and
//! only these names of it have to be seen from outside.

use std::collections::BTreeSet;
use std::fs;

use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::archive::ArchiveFile;
use rt_object::read::elf::ElfFile;

use crate::inputs::{Input, Kind, Reason};

/// Adds the names that the object `bytes` uses and does not have. What is no object, as the notes of `rustc` in its
/// libraries, needs nothing.
fn add(names: &mut BTreeSet<String>, bytes: &[u8]) {
    let Ok(file) = ElfFile::parse(bytes) else { return };
    let Ok(table) = file.sections().symbols(file.data(), elf::SHT_SYMTAB) else { return };
    let missing = table.enumerate().skip(1).filter(|(_, symbol)| symbol.st_shndx.get(LE) == elf::SHN_UNDEF);
    let missing = missing.filter_map(|(_, symbol)| std::str::from_utf8(table.symbol_name(&symbol).ok()?).ok());
    names.extend(missing.filter(|name| !name.is_empty()).map(str::to_owned));
}

/// The names that the files of `inputs` look for and do not have, in order. The runtime and the program are left out: they
/// are what the names are looked for in.
///
/// # Errors
///
/// A file that cannot be read.
pub fn needed(inputs: &[Input]) -> Result<Vec<String>, String> {
    let is_other = |input: &&Input| {
        !matches!(input.reason, Reason::Runtime | Reason::Application | Reason::Sections) && input.kind != Kind::Shared
    };
    let mut names = BTreeSet::new();
    for input in inputs.iter().filter(is_other) {
        let failed = |error: &dyn std::fmt::Display| format!("cannot read `{}`: {error}", input.path.display());
        let bytes = fs::read(&input.path).map_err(|error| failed(&error))?;
        if input.kind != Kind::Archive {
            add(&mut names, &bytes);
            continue;
        }
        let archive = ArchiveFile::parse(&bytes).map_err(|error| failed(&error))?;
        for member in archive.members() {
            let member = member.map_err(|error| failed(&error))?;
            add(&mut names, member.data());
        }
    }
    Ok(names.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rt_object::write::{Object, Symbol, SymbolSection};
    use rt_object::{Architecture, BinaryFormat, Endianness, SymbolFlags, SymbolKind, SymbolScope};

    use super::*;

    fn object(names: &[&str]) -> Vec<u8> {
        let mut object = Object::new(BinaryFormat::Elf, Architecture::X86_64, Endianness::Little);
        for name in names {
            object.add_symbol(Symbol {
                name: name.as_bytes().to_vec(),
                value: 0,
                size: 0,
                kind: SymbolKind::Text,
                scope: SymbolScope::Dynamic,
                weak: false,
                section: SymbolSection::Undefined,
                flags: SymbolFlags::None,
            });
        }
        object.write().expect("an object")
    }

    #[test]
    fn the_names_are_those_of_the_objects_and_the_members_of_the_archives() {
        let folder = std::env::temp_dir().join(format!("rt-needs-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let member = object(&["rt_string_new", "main"]);
        let mut archive = b"!<arch>\n".to_vec();
        for (name, bytes) in [("a.o/", &*member), ("notes/", b"no object!")] {
            archive.extend(format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 0, bytes.len()).bytes());
            archive.extend_from_slice(bytes);
            archive.resize(archive.len().next_multiple_of(2), b'\n');
        }
        let write = |name: &str, bytes: &[u8], kind, reason| {
            let path = folder.join(name);
            fs::write(&path, bytes).expect("a file");
            Input { path, kind, reason }
        };
        let inputs = [
            write("start.o", &object(&["main"]), Kind::Crt, Reason::Startup),
            write("app.o", &object(&["rt_throw"]), Kind::Object, Reason::Application),
            write("native.a", &archive, Kind::Archive, Reason::Ffi),
        ];
        let found = needed(&inputs);
        fs::remove_dir_all(&folder).expect("removed");
        assert_eq!(found, Ok(vec!["main".to_owned(), "rt_string_new".to_owned()]));
        let missing = Input { path: PathBuf::from("/none.o"), kind: Kind::Object, reason: Reason::Ffi };
        assert!(needed(&[missing]).is_err_and(|error| error.starts_with("cannot read `/none.o`")));
    }
}
