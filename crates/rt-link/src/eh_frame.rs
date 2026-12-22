//! The unwind information: which entries the executable has, and the table that finds them.

use std::collections::HashMap;

use rt_dwarf::constants::{DW_EH_PE_datarel, DW_EH_PE_pcrel, DW_EH_PE_sdata4, DW_EH_PE_udata4};
use rt_dwarf::read::{CieOrFde, EhFrame};
use rt_object::LittleEndian as LE;
use rt_object::read::elf::Rela;

use crate::resolve::{Definition, Program, SymbolId};
use crate::{Error, Result};

pub(crate) const NAME: &[u8] = b".eh_frame";

/// An entry of the `.eh_frame` of an object.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) object: usize,
    pub(crate) section: usize,
    /// Where it is in its section.
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The relocations of its bytes.
    pub(crate) relas: Vec<Rela>,
}

/// The entry of a function.
#[derive(Clone, Debug)]
pub(crate) struct Fde {
    pub(crate) entry: Entry,
    /// The entry it completes, in [`Frames::cies`].
    pub(crate) cie: usize,
    /// The offsets in the entry of the distance to its CIE and of the address of the function.
    pub(crate) cie_pointer: usize,
    pub(crate) function_pointer: usize,
    /// The object and the section of the function.
    pub(crate) function: (usize, usize),
}

/// The entries of all the objects.
#[derive(Debug, Default)]
pub(crate) struct Frames {
    pub(crate) cies: Vec<Entry>,
    pub(crate) fdes: Vec<Fde>,
    /// The entries of the functions of a section.
    pub(crate) by_section: HashMap<(usize, usize), Vec<usize>>,
}

pub(crate) fn parse(program: &Program<'_>) -> Result<Frames> {
    let mut frames = Frames::default();
    for (object, file) in program.objects.iter().enumerate() {
        for (section, content) in file.sections.iter().enumerate() {
            if content.name == NAME && !content.discarded {
                frames.add(program, object, section)?;
            }
        }
    }
    Ok(frames)
}

impl Frames {
    fn add(&mut self, program: &Program<'_>, object: usize, section: usize) -> Result<()> {
        let file = &program.objects[object];
        let content = &file.sections[section];
        let error = |error| Error::of(&file.name, format!("in .eh_frame: {error}"));
        let mut relas: Vec<Rela> = content.relas.iter().collect();
        relas.sort_by_key(|rela| rela.r_offset.get(LE));
        let entry = |start, end| {
            let below =
                |offset| relas.partition_point(|rela| rela.r_offset.get(LE) < offset as u64);
            let relas = relas[below(start)..below(end)].to_vec();
            Entry {
                object,
                section,
                start,
                end,
                relas,
            }
        };
        // The entries of this section by their offset.
        let mut cies = HashMap::new();
        for item in EhFrame::new(content.data, 0).entries() {
            let fde = match item.map_err(error)? {
                CieOrFde::Cie(cie) => {
                    cies.insert(cie.offset(), self.cies.len());
                    self.cies.push(entry(cie.offset(), cie.end()));
                    continue;
                }
                CieOrFde::Fde(fde) => fde,
            };
            let cie = cies.get(&fde.cie_offset());
            let cie = *cie
                .ok_or_else(|| Error::of(&file.name, "in .eh_frame: an entry without its CIE"))?;
            let entry = entry(fde.offset(), fde.end());
            let place = fde.initial_address_offset() as u64;
            // An entry without a relocation is of a function that the compiler removed.
            let Some(rela) = entry
                .relas
                .iter()
                .find(|rela| rela.r_offset.get(LE) == place)
            else {
                continue;
            };
            let symbol = program.symbol(object, rela.r_sym(LE, false) as usize)?;
            let Definition::Section {
                object: target,
                section: function,
                ..
            } = symbol.definition
            else {
                continue;
            };
            // The function of a repeated group is the one of another object, with its own entry.
            if target != object || file.sections[function].discarded {
                continue;
            }
            self.by_section
                .entry((object, function))
                .or_default()
                .push(self.fdes.len());
            self.fdes.push(Fde {
                cie,
                cie_pointer: fde.cie_pointer_offset() - fde.offset(),
                function_pointer: fde.initial_address_offset() - fde.offset(),
                function: (object, function),
                entry,
            });
        }
        Ok(())
    }
}

/// An entry in the output.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub(crate) entry: Entry,
    pub(crate) offset: u64,
    /// For the entry of a function: the offset of its CIE and of its two pointers in the entry.
    pub(crate) function: Option<(u64, usize, usize)>,
}

/// The entries of the functions of the executable, without repeated CIEs, and their size.
pub(crate) fn place(program: &Program<'_>, frames: &Frames) -> Result<(Vec<Placed>, u64)> {
    let mut placed = Vec::new();
    let mut size = 0;
    let mut offsets: HashMap<CieKey<'_>, u64> = HashMap::new();
    let mut of_cie: Vec<Option<u64>> = vec![None; frames.cies.len()];
    for fde in &frames.fdes {
        let (object, section) = fde.function;
        if !program.objects[object].sections[section].live {
            continue;
        }
        let cie = if let Some(offset) = of_cie[fde.cie] {
            offset
        } else {
            let entry = &frames.cies[fde.cie];
            let offset = *offsets.entry(cie_key(program, entry)?).or_insert(size);
            if offset == size {
                placed.push(Placed {
                    entry: entry.clone(),
                    offset,
                    function: None,
                });
                size += (entry.end - entry.start) as u64;
            }
            of_cie[fde.cie] = Some(offset);
            offset
        };
        placed.push(Placed {
            entry: fde.entry.clone(),
            offset: size,
            function: Some((cie, fde.cie_pointer, fde.function_pointer)),
        });
        size += (fde.entry.end - fde.entry.start) as u64;
    }
    // An entry of length 0 ends the section.
    Ok((placed, if size == 0 { 0 } else { size + 4 }))
}

/// Two CIEs are the same when their bytes and the symbols of their relocations are.
type CieKey<'data> = (&'data [u8], Vec<(u64, u32, SymbolId, i64)>);

fn cie_key<'data>(program: &Program<'data>, entry: &Entry) -> Result<CieKey<'data>> {
    let relas = entry.relas.iter().map(|rela| {
        let symbol = program.symbol(entry.object, rela.r_sym(LE, false) as usize)?;
        let offset = rela.r_offset.get(LE) - entry.start as u64;
        Ok((
            offset,
            rela.r_type(LE, false).0,
            symbol.id,
            rela.r_addend.get(LE),
        ))
    });
    let relas = relas.collect::<Result<_>>()?;
    let data = program.objects[entry.object].sections[entry.section].data;
    Ok((&data[entry.start..entry.end], relas))
}

/// The size of `.eh_frame_hdr` for the entries of `.eh_frame`.
pub(crate) fn header_size(placed: &[Placed]) -> u64 {
    12 + 8 * placed
        .iter()
        .filter(|entry| entry.function.is_some())
        .count() as u64
}

/// The bytes of `.eh_frame_hdr`: the table of the first address of each function and of its entry.
pub(crate) fn header(address: u64, eh_frame: u64, mut table: Vec<(u64, u64)>) -> Result<Vec<u8>> {
    let distance = |to: u64, from: u64| {
        i32::try_from(to.wrapping_sub(from) as i64)
            .map(i32::to_le_bytes)
            .map_err(|_| Error::new("the unwind information is more than 2 GiB away"))
    };
    table.sort_unstable();
    let mut out = vec![
        1,
        (DW_EH_PE_pcrel | DW_EH_PE_sdata4).0,
        DW_EH_PE_udata4.0,
        (DW_EH_PE_datarel | DW_EH_PE_sdata4).0,
    ];
    out.extend(distance(eh_frame, address + 4)?);
    out.extend((table.len() as u32).to_le_bytes());
    for (function, entry) in table {
        out.extend(distance(function, address)?);
        out.extend(distance(entry, address)?);
    }
    Ok(out)
}
