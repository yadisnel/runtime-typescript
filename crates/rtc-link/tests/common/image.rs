//! The manifest of the test programs, and what their executables hold.

use rt_names::Target;
use rt_object::read::elf::ElfFile;
use rtc_link::inputs::Libc;
use rtc_link::manifest::{Backend, Manifest, Mode};

pub fn manifest(target: Target, libc: Libc) -> Manifest {
    Manifest {
        name: "hello".to_owned(),
        version: "1.2.0".to_owned(),
        rt: "0.1.0".to_owned(),
        abi: 1,
        target,
        libc,
        mode: Mode::Development,
        backend: Backend::Cranelift,
        source_date: None,
        lock: None,
        features: Vec::new(),
        functions: Vec::new(),
    }
}

/// The contents of a section of an executable.
pub fn section(executable: &[u8], name: &str) -> Option<Vec<u8>> {
    let file = ElfFile::parse(executable).expect("an ELF file");
    let (_, section) = file.sections().section_by_name(name.as_bytes())?;
    Some(section.data(executable).expect("the contents").to_vec())
}
