//! The places that the machine code of an object comes from (052 FR-006), read from the DWARF 4 that LLVM writes with line
//! tables only: the rows of `.debug_line`, and the calls whose functions it put where the call was, from `.debug_info`.

use std::collections::HashMap;

use crate::elf::{Object, Place, Section, Symbol};

/// The parts of DWARF that the unit of a program with line tables only has.
const TAG_INLINED: u64 = 0x1D;
const AT_LOW_PC: u64 = 0x11;
const AT_HIGH_PC: u64 = 0x12;
const AT_RANGES: u64 = 0x55;
const AT_CALL_LINE: u64 = 0x59;

/// The size of an address.
const WORD: usize = 8;

/// The code of a function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code {
    pub symbol: String,
    pub size: u32,
    pub rows: Vec<Row>,
}

/// The place of the code from an offset on: a number of `module::Places`, with those of the calls it was in, the
/// outermost first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub offset: u32,
    pub place: u32,
    pub calls: Vec<u32>,
}

/// The code of a function that is where its call was.
#[derive(Clone, Debug)]
struct Inlined {
    start: Place,
    end: u64,
    depth: usize,
    call: u32,
}

struct Reader<'s, 'o> {
    section: &'s Section<'o>,
    at: usize,
}

impl Reader<'_, '_> {
    fn is_done(&self) -> bool {
        self.at >= self.section.bytes.len()
    }

    fn place(&mut self, size: usize) -> Place {
        let out = self.section.place(self.at, size);
        self.at += size;
        out
    }

    fn number(&mut self, size: usize) -> u64 {
        self.place(size).offset
    }

    fn count(&mut self, size: usize) -> usize {
        usize::try_from(self.number(size)).unwrap_or(usize::MAX)
    }

    fn leb128(&mut self) -> (u64, u32, u8) {
        let (mut value, mut shift) = (0_u64, 0_u32);
        loop {
            // Past the end every byte is 0, which ends the number.
            let byte = self.section.bytes.get(self.at).copied().unwrap_or_default();
            self.at += 1;
            value |= u64::from(byte & 0x7F).unbounded_shl(shift);
            shift += 7;
            if byte & 0x80 == 0 {
                return (value, shift, byte);
            }
        }
    }

    fn unsigned(&mut self) -> u64 {
        self.leb128().0
    }

    fn signed(&mut self) -> i64 {
        let (value, bits, last) = self.leb128();
        let sign = if last & 0x40 == 0 { 0 } else { u64::MAX.unbounded_shl(bits) };
        (value | sign).cast_signed()
    }

    fn skip(&mut self, size: u64) {
        self.at = self.at.saturating_add(usize::try_from(size).unwrap_or(usize::MAX));
    }

    fn skip_text(&mut self) {
        while self.section.bytes.get(self.at).is_some_and(|byte| *byte != 0) {
            self.at += 1;
        }
        self.at += 1;
    }
}

/// The settings of the lines of a unit.
struct Program {
    step: u64,
    line_base: i64,
    line_range: u64,
    first_special: u8,
    lengths: Vec<u8>,
    end: usize,
}

fn program(reader: &mut Reader<'_, '_>) -> Program {
    let length = reader.count(4);
    let end = reader.at.saturating_add(length);
    reader.skip(2);
    let header = reader.count(4);
    let start = reader.at.saturating_add(header);
    let step = reader.number(1);
    // The operations of an instruction, and whether a row starts a statement.
    reader.skip(2);
    let line_base = i64::from(reader.number(1).to_le_bytes()[0].cast_signed());
    let line_range = reader.number(1).max(1);
    let first_special = reader.number(1).to_le_bytes()[0];
    let lengths = (1..first_special).map(|_| reader.number(1).to_le_bytes()[0]).collect();
    reader.at = start;
    Program { step, line_base, line_range, first_special, lengths, end }
}

/// The rows of `.debug_line`: where each one starts and its line.
fn rows(section: &Section<'_>) -> Vec<(Place, u32)> {
    let mut reader = Reader { section, at: 0 };
    let mut out = Vec::new();
    while !reader.is_done() {
        let program = program(&mut reader);
        let (mut place, mut line) = (Place::default(), 1_i64);
        let mut add = |place: Place, line: i64| out.push((place, u32::try_from(line).unwrap_or_default()));
        while reader.at < program.end.min(section.bytes.len()) {
            let code = reader.number(1).to_le_bytes()[0];
            if code >= program.first_special {
                let code = u64::from(code - program.first_special);
                place.offset += code / program.line_range * program.step;
                line += program.line_base + (code % program.line_range).cast_signed();
                add(place, line);
                continue;
            }
            match code {
                0 => {
                    let size = reader.unsigned();
                    let end = reader.at.saturating_add(usize::try_from(size).unwrap_or(usize::MAX));
                    match reader.number(1) {
                        // The end of a sequence.
                        1 => (place, line) = (Place::default(), 1),
                        2 => place = reader.place(WORD),
                        _ => {}
                    }
                    reader.at = end;
                }
                1 => add(place, line),
                2 => place.offset += reader.unsigned() * program.step,
                3 => line += reader.signed(),
                8 => place.offset += u64::from(255 - program.first_special) / program.line_range * program.step,
                9 => place.offset += reader.number(2),
                _ => {
                    for _ in 0..program.lengths[usize::from(code) - 1] {
                        reader.unsigned();
                    }
                }
            }
        }
        reader.at = program.end;
    }
    out
}

/// A kind of entry of `.debug_info`.
#[derive(Clone, Debug)]
struct Kind {
    tag: u64,
    has_children: bool,
    /// The attributes, with their forms and the values that the kind itself has.
    attributes: Vec<(u64, u64)>,
}

fn kinds(section: &Section<'_>, at: usize) -> HashMap<u64, Kind> {
    /// `DW_FORM_implicit_const`.
    const IMPLICIT: u64 = 0x21;
    let mut reader = Reader { section, at };
    let mut out = HashMap::new();
    loop {
        let code = reader.unsigned();
        if code == 0 {
            return out;
        }
        let (tag, has_children) = (reader.unsigned(), reader.number(1) != 0);
        let mut attributes = Vec::new();
        loop {
            let (name, form) = (reader.unsigned(), reader.unsigned());
            if form == IMPLICIT {
                reader.signed();
            }
            if (name, form) == (0, 0) {
                break;
            }
            attributes.push((name, form));
        }
        out.insert(code, Kind { tag, has_children, attributes });
    }
}

/// The value of an attribute with a form of DWARF 4; none for a form that no unit of LLVM with line tables only has.
fn value(reader: &mut Reader<'_, '_>, form: u64) -> Option<Place> {
    let plain = |offset| Place { section: 0, offset };
    Some(match form {
        0x01 => reader.place(WORD),
        // `data1`, `flag` and `ref1`.
        0x0B | 0x0C | 0x11 => reader.place(1),
        0x05 | 0x12 => reader.place(2),
        // `data4`, `strp`, `ref_addr`, `ref4` and `sec_offset`.
        0x06 | 0x0E | 0x10 | 0x13 | 0x17 => reader.place(4),
        0x07 | 0x14 | 0x20 => reader.place(8),
        0x08 => {
            reader.skip_text();
            plain(0)
        }
        0x0D => plain(reader.signed().cast_unsigned()),
        0x0F | 0x15 => plain(reader.unsigned()),
        // `block1`, and `block` and `exprloc`.
        0x0A => {
            let size = reader.number(1);
            reader.skip(size);
            plain(0)
        }
        0x09 | 0x18 => {
            let size = reader.unsigned();
            reader.skip(size);
            plain(0)
        }
        0x19 => plain(1),
        _ => return None,
    })
}

/// The list at `at` of `.debug_ranges`, whose offsets count from `base`.
fn ranges(section: &Section<'_>, at: usize, mut base: Place) -> Vec<(Place, u64)> {
    let mut reader = Reader { section, at };
    let mut out = Vec::new();
    while !reader.is_done() {
        let (start, end) = (reader.place(WORD), reader.place(WORD));
        if start.section != 0 {
            out.push((start, end.offset));
        } else if start.offset == u64::MAX {
            base = end;
        } else if (start.offset, end.offset) == (0, 0) {
            break;
        } else {
            let start = Place { offset: base.offset + start.offset, ..base };
            out.push((start, base.offset + end.offset));
        }
    }
    out
}

/// The calls whose functions are where they were, in every unit of `.debug_info`.
fn inlined(object: &Object<'_>) -> Result<Vec<Inlined>, String> {
    let (info, abbreviations) = (object.section(".debug_info"), object.section(".debug_abbrev"));
    let lists = object.section(".debug_ranges");
    let mut reader = Reader { section: &info, at: 0 };
    let mut out = Vec::new();
    while !reader.is_done() {
        let length = reader.count(4);
        let end = reader.at.saturating_add(length);
        reader.skip(2);
        let kinds = kinds(&abbreviations, reader.count(4));
        reader.skip(1);
        let (mut depth, mut base) = (0_usize, None);
        while reader.at < end.min(info.bytes.len()) {
            let code = reader.unsigned();
            if code == 0 {
                depth = depth.saturating_sub(1);
                continue;
            }
            let kind = kinds.get(&code).ok_or("an entry of an unknown kind in the lines of LLVM")?;
            let mut found: HashMap<u64, Place> = HashMap::new();
            for (name, form) in &kind.attributes {
                let value = value(&mut reader, *form);
                found.insert(*name, value.ok_or_else(|| format!("the unknown form {form:#x} in the lines of LLVM"))?);
            }
            let low = found.get(&AT_LOW_PC).copied();
            // The first entry is that of the unit.
            let base = *base.get_or_insert(low.unwrap_or_default());
            if kind.tag == TAG_INLINED {
                let call = found.get(&AT_CALL_LINE).map_or(0, |line| u32::try_from(line.offset).unwrap_or_default());
                let listed = found.get(&AT_RANGES).map(|at| usize::try_from(at.offset).unwrap_or(usize::MAX));
                let listed = listed.map_or_else(Vec::new, |at| ranges(&lists, at, base));
                let whole = low.zip(found.get(&AT_HIGH_PC)).map(|(low, size)| (low, low.offset + size.offset));
                let all = whole.into_iter().chain(listed);
                out.extend(all.map(|(start, end)| Inlined { start, end, depth, call }));
            }
            depth += usize::from(kind.has_children);
        }
        reader.at = end;
    }
    Ok(out)
}

/// The rows of a function, with the calls that each one is in. Both lists are of its section and in their order.
fn rows_of(function: &Symbol, rows: &[(Place, u32)], calls: &[Inlined]) -> Vec<Row> {
    let (start, end) = (function.place.offset, function.place.offset + function.size);
    let mut out: Vec<Row> = Vec::new();
    let mut waiting = calls.iter().filter(|call| call.start.offset < end && call.end > start).peekable();
    let mut open: Vec<&Inlined> = Vec::new();
    for (place, line) in rows.iter().filter(|(place, _)| (start..end).contains(&place.offset)) {
        while let Some(call) = waiting.next_if(|call| call.start.offset <= place.offset) {
            open.push(call);
        }
        open.retain(|call| call.end > place.offset);
        // Line 0 is code of no place, which goes with what is before it.
        if *line == 0 {
            continue;
        }
        let mut inside = open.clone();
        inside.sort_by_key(|call| call.depth);
        let calls = inside.iter().map(|call| call.call).collect();
        out.push(Row { offset: u32::try_from(place.offset - start).unwrap_or(u32::MAX), place: *line, calls });
    }
    out
}

/// What a section of code has: the places of its instructions and the calls that LLVM inlined in it.
#[derive(Default)]
struct Contents {
    rows: Vec<(Place, u32)>,
    calls: Vec<Inlined>,
}

/// The functions of an object that come from the source, with their places.
///
/// # Errors
///
/// When the object has something that this version of LLVM does not write.
pub(crate) fn read(object: &Object<'_>) -> Result<Vec<Code>, String> {
    let mut by_section: HashMap<usize, Contents> = HashMap::new();
    for row in rows(&object.section(".debug_line")) {
        by_section.entry(row.0.section).or_default().rows.push(row);
    }
    for call in inlined(object)? {
        by_section.entry(call.start.section).or_default().calls.push(call);
    }
    for Contents { rows, calls } in by_section.values_mut() {
        rows.sort_by_key(|(place, _)| place.offset);
        calls.sort_by_key(|call| (call.start.offset, call.depth));
    }
    let functions = object.defined.iter().filter(|symbol| symbol.is_function);
    let codes = functions.filter_map(|function| {
        let Contents { rows, calls } = by_section.get(&function.place.section)?;
        let rows = rows_of(function, rows, calls);
        let size = u32::try_from(function.size).unwrap_or(u32::MAX);
        (!rows.is_empty()).then(|| Code { symbol: function.name.clone(), size, rows })
    });
    Ok(codes.collect())
}
