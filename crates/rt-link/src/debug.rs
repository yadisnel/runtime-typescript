//! The symbols and the debugging information, which are not loaded.

use rt_object::LittleEndian as LE;
use rt_object::elf::{self, SymbolSection};
use rt_object::endian::{U16, U32, U64};
use rt_object::read::Table;
use rt_object::read::elf::{Rela, Sym};

use crate::dynamic::{Strings, put};
use crate::file::{Extra, File};
use crate::layout::{Content, OutputSection};
use crate::parallel;
use crate::relocation::RelocationKind;
use crate::resolve::{Definition, SymbolId};
use crate::write::{self, Writer};
use crate::{Error, Result, text};

/// The relocations that a thread applies each time.
const RUN: usize = 32 << 10;

/// Some relocations of a section of an object, and the bytes of the output that they change.
struct Piece<'data, 'out> {
    object: usize,
    section: usize,
    relas: Table<'data, Rela>,
    /// Where `out` starts in the section.
    start: usize,
    out: &'out mut [u8],
}

/// Adds the debugging information and the symbols to a file.
pub(crate) fn add<'a>(writer: Writer<'_, 'a>, file: &mut File<'_, 'a>) -> Result<()> {
    for section in writer
        .layout
        .sections
        .iter()
        .filter(|section| !section.is_alloc())
    {
        let data = writer.debug_section(section)?;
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
    fn debug_section(&self, section: &OutputSection<'_>) -> Result<Vec<u8>> {
        let mut data = vec![0; section.size as usize];
        self.chunks(section, &mut data, &|_, _, _, _| Ok(()))?;
        let pieces = write::parts(section, &mut data).flat_map(|part| match part.chunk.content {
            Content::Input { object, section } => self.pieces(object, section, part.out),
            Content::Merged(_) | Content::Space(_) => Vec::new(),
        });
        let runs = parallel::runs(pieces, RUN, |piece| piece.relas.len());
        let relocate = |run: Vec<Piece<'_, '_>>| {
            run.into_iter()
                .try_for_each(|piece| self.relocate_debug(piece))
        };
        let done = parallel::each(self.options.threads, runs, relocate);
        if done.iter().all(Result::is_ok) {
            return Ok(data);
        }
        // Either there is an error, or the relocations of a section are not in the order of its bytes and a piece had
        // one of another. Without pieces the error is the right one.
        self.chunks(section, &mut data, &|object, section, out, _| {
            self.relocate_debug(Piece {
                object,
                section,
                relas: self.program.objects[object].sections[section].relas,
                start: 0,
                out,
            })
        })?;
        Ok(data)
    }

    /// Splits the relocations of a section, which compilers write in the order of its bytes.
    fn pieces<'out>(
        &self,
        object: usize,
        section: usize,
        out: &'out mut [u8],
    ) -> Vec<Piece<'_, 'out>> {
        let relas = self.program.objects[object].sections[section].relas;
        let mut pieces = Vec::new();
        let (mut rest, mut start) = (out, 0);
        for first in (0..relas.len()).step_by(RUN) {
            let next = relas.get(first + RUN);
            let end = next.map_or(usize::MAX, |rela| rela.r_offset.get(LE) as usize);
            let size = end.saturating_sub(start).min(rest.len());
            let (out, tail) = std::mem::take(&mut rest).split_at_mut(size);
            pieces.push(Piece {
                object,
                section,
                relas: relas.part(first, RUN),
                start,
                out,
            });
            start += size;
            rest = tail;
        }
        pieces
    }

    /// Relocates a piece of debugging information. What talks about code that is not in the executable gets an address
    /// that no code has.
    fn relocate_debug(&self, piece: Piece<'_, '_>) -> Result<()> {
        let Piece {
            object,
            section,
            relas,
            start,
            out,
        } = piece;
        let file = &self.program.objects[object];
        let input = &file.sections[section];
        // In the lists of ranges, 0 is the end.
        let missing = u64::from(matches!(input.name, b".debug_ranges" | b".debug_loc"));
        for rela in relas.iter() {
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
            let out = offset
                .checked_sub(start)
                .and_then(|offset| out.get_mut(offset..));
            info.write_to_buffer(value, out.unwrap_or_default())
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
