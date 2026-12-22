//! Reader of 64-bit little-endian ELF files, the ones of Linux on x86-64 and AArch64.
//!
//! [`ElfFile::parse`] reads the headers. The methods of the raw structures of [`crate::elf`] give access to the rest.

mod dynamic;
mod file;
mod section;
mod symbol;
mod version;

pub use dynamic::*;
pub use file::*;
pub use section::*;
pub use symbol::*;
pub use version::*;

use crate::LittleEndian;
use crate::elf;

/// The file header of a 64-bit little-endian file.
pub type FileHeader = elf::FileHeader64<LittleEndian>;
/// A program header of a 64-bit little-endian file.
pub type ProgramHeader = elf::ProgramHeader64<LittleEndian>;
/// A section header of a 64-bit little-endian file.
pub type SectionHeader = elf::SectionHeader64<LittleEndian>;
/// A symbol of a 64-bit little-endian file.
pub type Sym = elf::Sym64<LittleEndian>;
/// A relocation of a 64-bit little-endian file.
pub type Rela = elf::Rela64<LittleEndian>;
