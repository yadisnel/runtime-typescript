//! The DWARF 5 of a module for `gdb`, `lldb` and `perf` (`contracts/dwarf.md`): the lines of its
//! code, its functions with their variables, its bindings and its types.

/// The section that says to `gdb` which script prints the values.
const SCRIPTS_SECTION: &[u8] = b".debug_gdb_scripts";
/// An entry of that section: a Python file, which `gdb` looks for in its source path.
const PYTHON_SCRIPT: &[u8] = b"\x01rt_gdb.py\0";

mod inlined;
mod numbers;
mod places;
mod types;

use std::collections::HashMap;

use rt_dwarf::constants as dw;
use rt_dwarf::write::{
    Address, AttributeValue, DwarfUnit, EndianVec, Expression, FileId, LineProgram, LineString, Range, RangeList,
    RelocateWriter, Relocation, RelocationTarget, Sections, UnitEntryId,
};
use rt_dwarf::{Encoding, Format, LineEncoding, LittleEndian, SectionId};
use rt_object::write::{self as elf, Object, SymbolId};
use rt_object::{RelocationEncoding, RelocationFlags, RelocationKind, SectionKind};
use rtc_ir::{Module, Span, Type};

use crate::backend::CodegenError;
use crate::dwarf::types::Types;
use crate::names::frame;
use crate::rt_lines::FunctionLines;

pub use crate::dwarf::numbers::{add_numbers, made};
pub use crate::dwarf::places::{Holder, Place, Register, Whereabouts};

const ENCODING: Encoding = Encoding { address_size: 8, format: Format::Dwarf32, version: 5 };
/// The directory of the compilation: the one of the project, whichever it is, so the output does not depend on it.
const DIRECTORY: &str = ".";
const PRODUCER: &str = concat!("rt ", env!("CARGO_PKG_VERSION"));

/// The code of a function.
#[derive(Clone, Debug)]
pub struct FunctionDebug<'a> {
    /// Its symbol in the object.
    pub symbol: SymbolId,
    /// Where it is declared.
    pub span: Span,
    /// The type of its result.
    pub ret: &'a Type,
    /// The places of its code.
    pub lines: &'a FunctionLines,
    /// Its variables.
    pub variables: Vec<Variable>,
}

/// A variable of a function.
#[derive(Clone, Debug)]
pub struct Variable {
    /// Its name.
    pub name: String,
    /// Its type.
    pub ty: Type,
    /// Whether it is a parameter.
    pub is_parameter: bool,
    /// The inlined call whose function has it, from 1; 0 for one of the function itself.
    pub call: u32,
    /// The values that hold it, in the order of the IR.
    pub holders: Vec<Holder>,
}

/// A section with the relocations it needs.
#[derive(Clone, Debug)]
struct Section {
    bytes: EndianVec<LittleEndian>,
    relocations: Vec<Relocation>,
}

impl RelocateWriter for Section {
    type Writer = EndianVec<LittleEndian>;

    fn writer(&self) -> &Self::Writer {
        &self.bytes
    }

    fn writer_mut(&mut self) -> &mut Self::Writer {
        &mut self.bytes
    }

    fn relocate(&mut self, relocation: Relocation) {
        self.relocations.push(relocation);
    }
}

/// The unit of a module while it is made. Its addresses name symbols by their place in `symbols`.
struct Unit<'a> {
    module: &'a Module,
    dwarf: DwarfUnit,
    files: Vec<FileId>,
    types: Types<'a>,
    symbols: Vec<SymbolId>,
    /// The entries of the functions with inlined calls, by name.
    origins: HashMap<String, UnitEntryId>,
}

/// Names the script of `gdb` in the program object, once in each executable.
pub fn add_scripts(object: &mut Object<'_>) {
    let section = object.add_section(Vec::new(), SCRIPTS_SECTION.to_vec(), SectionKind::Debug);
    object.append_section_data(section, PYTHON_SCRIPT, 1);
}

/// Adds to `object`, the object of `module`, the sections that describe `functions` and `globals`, the bindings of the
/// module by their index. `files` are those that the places of the code name, and `made` the types of the objects that
/// a debugger finds by the number in their header.
///
/// # Errors
///
/// When a section does not fit in 4 GiB.
pub fn add(
    object: &mut Object<'_>,
    (module, files): (&Module, &[String]),
    functions: &[FunctionDebug<'_>],
    globals: &[(u32, SymbolId)],
    made: &[Type],
) -> Result<(), CodegenError> {
    let failed = |message: String| CodegenError::new(&*module.name, message);
    let mut unit = Unit::new(module, files);
    for function in functions {
        unit.function(function);
    }
    for (global, symbol) in globals {
        unit.global(*global, *symbol);
    }
    unit.ranges(functions);
    for ty in made {
        unit.types.numbered(&mut unit.dwarf, ty);
    }
    let empty = Section { bytes: EndianVec::new(LittleEndian), relocations: Vec::new() };
    let mut sections = Sections::new(empty);
    unit.dwarf.write(&mut sections).map_err(|error| failed(error.to_string()))?;
    write(object, &sections, &unit.symbols).map_err(|error| failed(error.to_string()))
}

/// Copies the sections with something to `object`.
fn write(object: &mut Object<'_>, sections: &Sections<Section>, symbols: &[SymbolId]) -> elf::Result<()> {
    let mut made = Vec::new();
    let mut ids: HashMap<SectionId, elf::SectionId> = HashMap::new();
    sections.for_each(|id, section| {
        if !section.bytes.slice().is_empty() {
            let added = object.add_section(Vec::new(), id.name().as_bytes().to_vec(), SectionKind::Debug);
            object.append_section_data(added, section.bytes.slice(), 1);
            ids.insert(id, added);
            made.push((added, &section.relocations));
        }
        Ok(())
    })?;
    for (section, relocations) in made {
        for relocation in relocations {
            let symbol = match relocation.target {
                RelocationTarget::Symbol(index) => symbols[index],
                RelocationTarget::Section(id) => object.section_symbol(ids[&id]),
            };
            let flags = RelocationFlags::Generic {
                kind: RelocationKind::Absolute,
                encoding: RelocationEncoding::Generic,
                size: relocation.size * 8,
            };
            let offset = relocation.offset as u64;
            object.add_relocation(section, elf::Relocation { offset, symbol, addend: relocation.addend, flags })?;
        }
    }
    Ok(())
}

impl<'a> Unit<'a> {
    fn new(module: &'a Module, files: &[String]) -> Self {
        let mut dwarf = DwarfUnit::new(ENCODING);
        let name = files.first().unwrap_or(&module.name);
        let directory = LineString::new(DIRECTORY, ENCODING, &mut dwarf.line_strings);
        let main = LineString::new(name.as_str(), ENCODING, &mut dwarf.line_strings);
        let mut program = LineProgram::new(ENCODING, LineEncoding::default(), directory, None, main, None);
        let directory = program.default_directory();
        let mut add = |file: &String| {
            let file = LineString::new(file.as_str(), ENCODING, &mut dwarf.line_strings);
            program.add_file(file, directory, None)
        };
        let files = files.iter().map(&mut add).collect();
        dwarf.unit.line_program = program;
        let root = dwarf.unit.root();
        for (at, text) in [(dw::DW_AT_producer, PRODUCER), (dw::DW_AT_name, name), (dw::DW_AT_comp_dir, DIRECTORY)] {
            let text = AttributeValue::StringRef(dwarf.strings.add(text));
            dwarf.unit.get_mut(root).set(at, text);
        }
        // No debugger knows TypeScript; with C they print the objects and read `user.name` through a pointer.
        dwarf.unit.get_mut(root).set(dw::DW_AT_language, AttributeValue::Language(dw::DW_LANG_C11));
        Self { module, dwarf, files, types: Types::new(module), symbols: Vec::new(), origins: HashMap::new() }
    }

    /// The address `addend` bytes after the start of `symbol`.
    fn address(&mut self, symbol: SymbolId) -> Address {
        // Each function and each binding comes once.
        self.symbols.push(symbol);
        Address::Symbol { symbol: self.symbols.len() - 1, addend: 0 }
    }

    fn set(&mut self, entry: UnitEntryId, attributes: impl IntoIterator<Item = (dw::DwAt, AttributeValue)>) {
        for (name, value) in attributes {
            self.dwarf.unit.get_mut(entry).set(name, value);
        }
    }

    /// A new entry under `parent` with a name and a type, when it has one.
    fn named(&mut self, parent: UnitEntryId, tag: dw::DwTag, name: &str, ty: &Type) -> UnitEntryId {
        let entry = self.dwarf.unit.add(parent, tag);
        let name = AttributeValue::StringRef(self.dwarf.strings.add(name));
        self.set(entry, [(dw::DW_AT_name, name)]);
        if let Some(ty) = self.types.of(&mut self.dwarf, ty) {
            self.set(entry, [(dw::DW_AT_type, AttributeValue::UnitRef(ty))]);
        }
        entry
    }

    fn function(&mut self, function: &FunctionDebug<'_>) {
        let address = self.address(function.symbol);
        self.lines(function, address);
        let root = self.dwarf.unit.root();
        let entry = self.named(root, dw::DW_TAG_subprogram, &function.lines.object_symbol(), function.ret);
        let mut frame_base = Expression::new();
        frame_base.op(dw::DW_OP_call_frame_cfa);
        let Span { file, line, column, .. } = function.span;
        let file = self.files.get(file as usize).copied();
        self.set(
            entry,
            [
                (dw::DW_AT_low_pc, AttributeValue::Address(address)),
                (dw::DW_AT_high_pc, AttributeValue::Udata(function.lines.size.into())),
                (dw::DW_AT_frame_base, AttributeValue::Exprloc(frame_base)),
                (dw::DW_AT_decl_file, AttributeValue::FileIndex(file)),
                (dw::DW_AT_decl_line, AttributeValue::Udata(line.into())),
                (dw::DW_AT_decl_column, AttributeValue::Udata(column.into())),
                (dw::DW_AT_prototyped, AttributeValue::FlagPresent),
            ],
        );
        if frame(&function.lines.symbol).hidden {
            self.set(entry, [(dw::DW_AT_artificial, AttributeValue::FlagPresent)]);
        }
        // The parameters come first: a debugger takes them in order as the arguments of the call.
        for is_parameter in [true, false] {
            for variable in function.variables.iter().filter(|v| v.call == 0 && v.is_parameter == is_parameter) {
                self.variable(entry, variable, address);
            }
        }
        self.inlined(function, entry, address);
    }

    fn variable(&mut self, function: UnitEntryId, variable: &Variable, start: Address) {
        let tag = if variable.is_parameter { dw::DW_TAG_formal_parameter } else { dw::DW_TAG_variable };
        let entry = self.named(function, tag, &variable.name, &variable.ty);
        let list = places::list(self.module, self.types.shapes(), &variable.holders, start);
        if !list.0.is_empty() {
            let list = AttributeValue::LocationListRef(self.dwarf.unit.locations.add(list));
            self.set(entry, [(dw::DW_AT_location, list)]);
        }
    }

    /// The rows of the lines of a function, which is a sequence of its own because the linker places it.
    fn lines(&mut self, function: &FunctionDebug<'_>, start: Address) {
        let program = &mut self.dwarf.unit.line_program;
        program.begin_sequence(Some(start));
        for (index, from) in function.lines.rows.iter().enumerate() {
            let Some(file) = self.files.get(from.file as usize) else { continue };
            let row = program.row();
            row.address_offset = from.offset.into();
            row.file = *file;
            // The code before the second place saves registers; a breakpoint on the function goes after it.
            row.prologue_end = index == 1;
            (row.line, row.column) = (from.line.into(), from.column.into());
            program.generate_row();
        }
        program.end_sequence(function.lines.size.into());
    }

    fn global(&mut self, index: u32, symbol: SymbolId) {
        let global = &self.module.globals[index as usize];
        let name = global.name.split_once('#').map_or(&*global.name, |(_, name)| name);
        // The flag that says whether a declaration ran is not in the source.
        if name.contains('@') {
            return;
        }
        let address = self.address(symbol);
        let mut location = Expression::new();
        location.op_addr(address);
        let root = self.dwarf.unit.root();
        let entry = self.named(root, dw::DW_TAG_variable, name, &global.ty);
        self.set(entry, [(dw::DW_AT_location, AttributeValue::Exprloc(location))]);
    }

    /// The ranges of the unit: one for each function. The symbols of the functions are the first ones.
    fn ranges(&mut self, functions: &[FunctionDebug<'_>]) {
        let range = |(symbol, function): (usize, &FunctionDebug<'_>)| Range::StartLength {
            begin: Address::Symbol { symbol, addend: 0 },
            length: function.lines.size.into(),
        };
        let ranges = RangeList(functions.iter().enumerate().map(range).collect());
        let ranges = AttributeValue::RangeListRef(self.dwarf.unit.ranges.add(ranges));
        let root = self.dwarf.unit.root();
        self.set(root, [(dw::DW_AT_low_pc, AttributeValue::Address(Address::Constant(0))), (dw::DW_AT_ranges, ranges)]);
    }
}
