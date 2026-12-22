//! The symbols and the debugging information, which are not loaded.

use rt_object::LittleEndian as LE;
use rt_object::elf::{self, SymbolSection};
use rt_object::endian::{U16, U32, U64};
use rt_object::read::elf::Sym;

use crate::dynamic::{Strings, put};
use crate::file::{Extra, File};
use crate::relocation::RelocationKind;
use crate::resolve::{Definition, SymbolId};
use crate::write::Writer;
use crate::{Error, Result, text};

/// Adds the debugging information and the symbols to a file.
pub(crate) fn add<'a>(writer: Writer<'_, 'a>, file: &mut File<'_, 'a>) -> Result<()> {
    for section in writer
        .layout
        .sections
        .iter()
        .filter(|section| !section.is_alloc())
    {
        let mut data = vec![0; section.size as usize];
        writer.chunks(section, &mut data, &|object, input, out, _| {
            writer.relocate_debug(object, input, out)
        })?;
        file.add(Extra::new(
            section.name,
            section.sh_type,
            section.align,
            data,
        ));
    }
    let (symbols, strings, locals) = writer.symbols()?;
    file.add(Extra {
        info: locals,
        ..Extra::new(b".symtab", elf::SHT_SYMTAB, 8, symbols)
    });
    file.add(Extra::new(b".strtab", elf::SHT_STRTAB, 1, strings));
    Ok(())
}

/// The section that names the file with the debugging information.
pub(crate) fn link<'a>(name: &str, file: &[u8]) -> Extra<'a> {
    let mut data = name.as_bytes().to_vec();
    data.resize((data.len() + 1).next_multiple_of(4), 0);
    data.extend(crc32(file).to_le_bytes());
    Extra::new(b".gnu_debuglink", elf::SHT_PROGBITS, 4, data)
}

/// The CRC-32 of IEEE 802.3, the one debuggers check.
fn crc32(data: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xedb8_8320;
    let table: Vec<u32> = (0..256)
        .map(|byte| {
            (0..8).fold(byte, |crc, _| {
                if crc & 1 == 1 {
                    crc >> 1 ^ POLYNOMIAL
                } else {
                    crc >> 1
                }
            })
        })
        .collect();
    !data.iter().fold(u32::MAX, |crc, &byte| {
        table[usize::from(crc as u8 ^ byte)] ^ crc >> 8
    })
}

impl Writer<'_, '_> {
    /// Relocates a section of debugging information. What talks about code that is not in the executable gets an address
    /// that no code has.
    fn relocate_debug(&self, object: usize, section: usize, out: &mut [u8]) -> Result<()> {
        let file = &self.program.objects[object];
        let input = &file.sections[section];
        // In the lists of ranges, 0 is the end.
        let missing = u64::from(matches!(input.name, b".debug_ranges" | b".debug_loc"));
        for rela in input.relas.iter() {
            let r_type = rela.r_type(LE, false);
            let info = self.program.machine.relocation(r_type);
            let info = info.filter(|info| {
                matches!(
                    info.kind,
                    RelocationKind::Absolute | RelocationKind::DtpOff | RelocationKind::None
                )
            });
            let info = info.ok_or_else(|| {
                let place = text(input.name);
                Error::of(
                    &file.name,
                    format!("the relocation {} of {place} is not supported", r_type.0),
                )
            })?;
            if info.kind == RelocationKind::None {
                continue;
            }
            let symbol = self
                .program
                .symbol(object, rela.r_sym(LE, false) as usize)?;
            let id = match symbol.id {
                SymbolId::Global(global) => global,
                SymbolId::Local { .. } => usize::MAX,
            };
            let address = match symbol.definition {
                Definition::Undefined => None,
                definition => {
                    self.layout
                        .address(definition, &symbol.sym, rela.r_addend.get(LE), id)
                }
            };
            let value = match (address, info.kind) {
                (Some(address), RelocationKind::DtpOff) => {
                    address.wrapping_sub(self.layout.tls.start)
                }
                (address, _) => address.unwrap_or(missing),
            };
            let offset = rela.r_offset.get(LE) as usize;
            info.write_to_buffer(value, out.get_mut(offset..).unwrap_or_default())
                .map_err(|problem| {
                    self.at(object, section, offset, symbol.id, &Error::new(problem))
                })?;
        }
        Ok(())
    }

    /// The table of symbols, its strings and the number of local ones.
    fn symbols(&self) -> Result<(Vec<u8>, Vec<u8>, u32)> {
        let mut table = Vec::new();
        let mut strings = Strings::default();
        put(&mut table, &Sym::default());
        for (object, file) in self.program.objects.iter().enumerate() {
            for (index, sym) in file.symbols.enumerate().skip(1) {
                let is_plain = !matches!(sym.st_type(), elf::STT_SECTION | elf::STT_FILE);
                if sym.st_bind() != elf::STB_LOCAL || !is_plain {
                    continue;
                }
                let name = file.symbol_name(&sym)?;
                // The compilers name with .L what is of no interest outside the object.
                if !name.is_empty() && !name.starts_with(b".L") {
                    let symbol = self.program.symbol(object, index.0)?;
                    self.put_symbol(&mut table, &mut strings, name, symbol.definition, &sym);
                }
            }
        }
        let locals = table.len() / size_of::<Sym>();
        for global in &self.program.globals {
            self.put_symbol(
                &mut table,
                &mut strings,
                global.name,
                global.definition,
                &global.sym,
            );
        }
        Ok((table, strings.0, locals as u32))
    }

    /// Adds a symbol that is in the executable.
    fn put_symbol(
        &self,
        table: &mut Vec<u8>,
        strings: &mut Strings,
        name: &[u8],
        definition: Definition<'_>,
        sym: &Sym,
    ) {
        let Definition::Section {
            object,
            section,
            value,
        } = definition
        else {
            return;
        };
        let Some((output, offset)) = self.layout.place(object, section, value) else {
            return;
        };
        let output_section = &self.layout.sections[output];
        if !output_section.is_alloc() {
            return;
        }
        let address = output_section.address + offset;
        let is_tls = sym.st_type() == elf::STT_TLS;
        let value = if is_tls {
            address.wrapping_sub(self.layout.tls.start)
        } else {
            address
        };
        put(
            table,
            &Sym {
                st_name: U32::new(LE, strings.add(name)),
                st_shndx: U16::new(LE, SymbolSection::new(output as u32 + 1)),
                st_value: U64::new(LE, value),
                ..*sym
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_links() {
        // The check value of the catalogue of CRC algorithms.
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let section = link("app.debug", b"123456789");
        assert_eq!(section.data[..12], *b"app.debug\0\0\0");
        assert_eq!(section.data[12..], 0xcbf4_3926u32.to_le_bytes());
    }
}
