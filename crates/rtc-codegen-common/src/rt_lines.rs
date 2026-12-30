//! The table `.rt_lines` (017 FR-004, `contracts/rt-lines.md`): the part that each module has (012 FR-004), and the object
//! that joins them, where the linker writes how far each function is.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use rt_dwarf::leb128::write::Leb128;
use rt_object::write::{Object, Relocation, StandardSegment, Symbol, SymbolSection};
use rt_object::{
    Architecture, BinaryFormat, Endianness, RelocationEncoding, RelocationFlags, RelocationKind, SectionKind,
    SymbolFlags, SymbolKind, SymbolScope,
};

use rtc_ir::InlinedCall;

use crate::backend::{CodegenError, ObjectFile, Target};
use crate::names::{self, frame};
use crate::type_tables::TypeFragment;

/// The places of the source of the code of a module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineFragment {
    /// The files the rows name.
    pub files: Vec<String>,
    /// The functions, in the order of the module.
    pub functions: Vec<FunctionLines>,
}

/// The places of a function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionLines {
    /// Its name in the IR.
    pub symbol: String,
    /// What its symbol has after its name when it is a copy that LLVM made for some arguments, as `.specialized.1`.
    pub copy: String,
    /// The bytes of its code.
    pub size: u32,
    /// The calls whose functions it has the code of, as in [`Function::inlined`](rtc_ir::Function::inlined).
    pub inlined: Vec<InlinedCall>,
    /// Its rows, by offset; each one holds up to the next.
    pub rows: Vec<Row>,
}

/// The place of the source of the code from an offset on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The offset from the start of the function.
    pub offset: u32,
    /// The index of the file in [`LineFragment::files`].
    pub file: u32,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
    /// The call of [`FunctionLines::inlined`] that brought the code, from 1; 0 for the code of the function itself.
    pub call: u32,
}

impl FunctionLines {
    /// The places of a function of `size` bytes: `rows` in the order of their offsets, without those that repeat the
    /// place of the row before.
    #[must_use]
    pub fn new(symbol: String, size: u32, inlined: Vec<InlinedCall>, rows: impl IntoIterator<Item = Row>) -> Self {
        let mut kept: Vec<Row> = Vec::new();
        for row in rows {
            let place = |r: &Row| (r.file, r.line, r.column, r.call);
            match kept.last_mut() {
                Some(last) if place(last) == place(&row) => {}
                Some(last) if last.offset == row.offset => *last = row,
                _ => kept.push(row),
            }
        }
        Self { symbol, copy: String::new(), size, inlined, rows: kept }
    }

    /// Its symbol in the object.
    #[must_use]
    pub fn object_symbol(&self) -> String {
        names::symbol(&self.symbol) + &self.copy
    }
}

/// The magic number and the version at the start of the table (017 `contracts/rt-lines.md`).
const MAGIC: [u8; 4] = *b"RTLN";
const VERSION: u16 = 2;
const HEADER: usize = 20;
/// The bytes of the start, the size and the record of a function.
const FUNCTION: usize = 12;
/// The bit of a function the compiler added.
const HIDDEN: u64 = 1;
/// What the name of the function that goes on after the waits of another one has after the name of that one.
const RESUMED: &str = ".@resume";
/// The alignment of the table.
const ALIGN: u64 = 4;
/// The symbol of the table, by which the start of the program finds it, and its object.
const SYMBOL: &str = "rt_program_lines";
const OBJECT: &str = "@lines";

/// Texts and records, which the fixed part of the table names by their place.
#[derive(Default)]
struct Tail<'t> {
    /// Where the tail starts in the table.
    start: usize,
    bytes: Vec<u8>,
    texts: HashMap<Cow<'t, str>, u32>,
    /// The `async` functions that wait: they only make the state and call the one that has their code.
    starts: HashSet<&'t str>,
}

fn unsigned(out: &mut Vec<u8>, value: u64) {
    out.extend(Leb128::unsigned(value).bytes());
}

fn numbers<const N: usize>(out: &mut Vec<u8>, values: [u64; N]) {
    for value in values {
        unsigned(out, value);
    }
}

fn signed(out: &mut Vec<u8>, value: i64) {
    out.extend(Leb128::signed(value).bytes());
}

impl<'t> Tail<'t> {
    fn at(&self) -> Result<u32, CodegenError> {
        let too_large = |_| CodegenError::new(OBJECT, "the table of lines takes more than 4 GiB");
        u32::try_from(self.start + self.bytes.len()).map_err(too_large)
    }

    /// The place of a text, which is written once.
    fn text(&mut self, text: Cow<'t, str>) -> Result<u32, CodegenError> {
        if let Some(at) = self.texts.get(&text) {
            return Ok(*at);
        }
        let at = self.at()?;
        self.bytes.extend(Leb128::unsigned(text.len() as u64).bytes());
        self.bytes.extend(text.as_bytes());
        self.texts.insert(text, at);
        Ok(at)
    }

    /// The flags and the place of the name of the function with this symbol.
    fn name(&mut self, symbol: &str) -> Result<[u64; 2], CodegenError> {
        let frame = frame(symbol);
        let hidden = frame.hidden || self.starts.contains(symbol);
        Ok([u64::from(hidden) * HIDDEN, self.text(Cow::Owned(frame.text))?.into()])
    }

    /// The record of a function whose files have the indices `files` in the table.
    fn record(&mut self, function: &FunctionLines, files: &[u32]) -> Result<u32, CodegenError> {
        let own = self.name(&function.symbol)?;
        let calls = function.inlined.iter().map(|call| Ok((self.name(&call.function)?, call.at)));
        let calls = calls.collect::<Result<Vec<_>, CodegenError>>()?;
        let at = self.at()?;
        let out = &mut self.bytes;
        numbers(out, own);
        unsigned(out, calls.len() as u64);
        for (name, at) in calls {
            numbers(out, name);
            numbers(out, [files[at.file as usize], at.line, at.column, at.call].map(u64::from));
        }
        unsigned(out, function.rows.len() as u64);
        let mut before = (Row { offset: 0, file: 0, line: 0, column: 0, call: 0 }, 0);
        for row in &function.rows {
            let file = files[row.file as usize];
            let changes = file != before.1;
            let moves = row.call != before.0.call;
            unsigned(out, u64::from(row.offset - before.0.offset) << 2 | u64::from(moves) << 1 | u64::from(changes));
            if changes {
                unsigned(out, u64::from(file));
            }
            if moves {
                unsigned(out, u64::from(row.call));
            }
            signed(out, i64::from(row.line) - i64::from(before.0.line));
            unsigned(out, u64::from(row.column));
            before = (*row, file);
        }
        Ok(at)
    }
}

fn count(number: usize) -> Result<u32, CodegenError> {
    u32::try_from(number).map_err(|_| CodegenError::new(OBJECT, "the program has too many functions"))
}

/// The table of the program with these fragments, whose functions have a start of zero.
fn encode(fragments: &[&LineFragment]) -> Result<Vec<u8>, CodegenError> {
    let mut files: Vec<&str> = fragments.iter().flat_map(|fragment| &fragment.files).map(String::as_str).collect();
    files.sort_unstable();
    files.dedup();
    let functions = count(fragments.iter().map(|fragment| fragment.functions.len()).sum())?;
    let start = HEADER + functions as usize * FUNCTION + files.len() * 4;
    let all = fragments.iter().flat_map(|fragment| &fragment.functions);
    let starts = all.filter_map(|function| function.symbol.strip_suffix(RESUMED)).collect();
    let mut tail = Tail { start, starts, ..Tail::default() };
    let mut fixed = Vec::new();
    for fragment in fragments {
        let index = |file: &String| files.binary_search(&&**file).map_or(Ok(0), count);
        let indices = fragment.files.iter().map(index).collect::<Result<Vec<_>, _>>()?;
        for function in &fragment.functions {
            fixed.extend([0, function.size, tail.record(function, &indices)?]);
        }
    }
    for file in &files {
        fixed.push(tail.text(Cow::Borrowed(file))?);
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend([0; 2]);
    for word in [tail.at()?, functions, count(files.len())?].into_iter().chain(fixed) {
        out.extend(word.to_le_bytes());
    }
    out.extend(tail.bytes);
    Ok(out)
}

/// The object `@lines` of a program: its table of lines, under the symbol `rt_program_lines`.
///
/// # Errors
///
/// When the table does not fit in 4 GiB.
pub fn object(fragments: &[&LineFragment], target: Target) -> Result<ObjectFile, CodegenError> {
    let architecture = match target {
        Target::X64 => Architecture::X86_64,
        Target::Arm64 => Architecture::Aarch64,
    };
    let table = encode(fragments)?;
    let mut object = Object::new(BinaryFormat::Elf, architecture, Endianness::Little);
    let segment = object.segment_name(StandardSegment::Data).to_vec();
    let section = object.add_section(segment, b".rt_lines".to_vec(), SectionKind::ReadOnlyData);
    object.append_section_data(section, &table, ALIGN);
    let symbol = |name: &str, kind, size, section| Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size,
        kind,
        scope: SymbolScope::Linkage,
        weak: false,
        section,
        flags: SymbolFlags::None,
    };
    object.add_symbol(symbol(SYMBOL, SymbolKind::Data, table.len() as u64, SymbolSection::Section(section)));
    let functions = fragments.iter().flat_map(|fragment| &fragment.functions);
    for (offset, function) in (HEADER as u64..).step_by(FUNCTION).zip(functions) {
        let name = function.object_symbol();
        let symbol = object.add_symbol(symbol(&name, SymbolKind::Text, 0, SymbolSection::Undefined));
        let flags = RelocationFlags::Generic {
            kind: RelocationKind::Relative,
            encoding: RelocationEncoding::Generic,
            size: 32,
        };
        // The distance is from the table and not from the field.
        let relocation = Relocation { offset, symbol, addend: offset.cast_signed(), flags };
        object.add_relocation(section, relocation).map_err(|error| failed(&error))?;
    }
    let bytes = object.write().map_err(|error| failed(&error))?;
    Ok(ObjectFile { name: OBJECT.to_owned(), bytes, lines: LineFragment::default(), types: TypeFragment::default() })
}

fn failed(error: &rt_object::write::Error) -> CodegenError {
    CodegenError::new(OBJECT, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{FunctionLines, Row};

    fn row(offset: u32, line: u32) -> Row {
        Row { offset, file: 0, line, column: 1, call: 0 }
    }

    #[test]
    fn a_row_says_something_new() {
        let inlined = Row { call: 1, ..row(14, 3) };
        let rows = [row(0, 3), row(4, 3), row(8, 4), row(8, 5), row(12, 3), inlined];
        let lines = FunctionLines::new("f".to_owned(), 16, Vec::new(), rows);
        assert_eq!(lines.rows, [row(0, 3), row(8, 5), row(12, 3), inlined]);
    }
}
