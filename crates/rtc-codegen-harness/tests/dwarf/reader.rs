//! A reader of the DWARF 5 of an executable, with the forms that the back ends write. It is written from the standard
//! and shares only the constants with the writer.

use std::collections::HashMap;

use rt_dwarf::constants as dw;
use rt_object::read::elf::ElfFile;

/// An entry of `.debug_info`.
#[derive(Debug, Clone)]
pub struct Entry {
    pub at: u64,
    pub tag: dw::DwTag,
    attributes: Vec<(dw::DwAt, Value)>,
    pub children: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Number(u64),
    Text(String),
    Bytes(Vec<u8>),
}

/// A row of `.debug_line`; `line` is 0 at the end of a sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub address: u64,
    pub file: String,
    pub line: u64,
    pub column: u64,
}

/// The tag of an entry, whether it has children, and the names and the forms of its attributes.
type Abbreviation = (dw::DwTag, bool, Vec<(dw::DwAt, dw::DwForm)>);

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        taken
    }

    fn number(&mut self, size: usize) -> u64 {
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(self.take(size));
        u64::from_le_bytes(bytes)
    }

    fn byte(&mut self) -> u8 {
        self.take(1)[0]
    }

    /// The bits of a LEB128 number and how many there are.
    fn leb(&mut self) -> (u64, u32) {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = self.byte();
            value |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                return (value, shift);
            }
        }
    }

    fn unsigned(&mut self) -> u64 {
        self.leb().0
    }

    fn signed(&mut self) -> i64 {
        let (value, bits) = self.leb();
        let unused = 64 - bits.min(64);
        (value << unused).cast_signed() >> unused
    }

    fn text(&mut self) -> String {
        let end = self.0.iter().position(|byte| *byte == 0).expect("the end of a text");
        let text = String::from_utf8(self.take(end).to_vec()).expect("a text");
        self.byte();
        text
    }

    fn after(bytes: &'a [u8], at: u64) -> Self {
        Self(&bytes[usize::try_from(at).expect("64 bits")..])
    }
}

/// The debugging information of an executable.
pub struct Dwarf<'a> {
    sections: HashMap<String, &'a [u8]>,
}

fn short(form: u16) -> dw::DwForm {
    dw::DwForm(form)
}

impl<'a> Dwarf<'a> {
    pub fn new(file: &ElfFile<'a>) -> Self {
        let table = file.sections();
        let sections = table.enumerate().filter_map(|(_, section)| {
            let name = String::from_utf8(table.section_name(&section).ok()?.to_vec()).ok()?;
            name.starts_with(".debug_").then(|| (name, section.data(file.data()).expect("its bytes")))
        });
        Self { sections: sections.collect() }
    }

    fn section(&self, name: &str) -> &'a [u8] {
        self.sections.get(name).unwrap_or_else(|| panic!("the section {name}"))
    }

    fn value(&self, from: &mut Bytes<'a>, form: dw::DwForm, unit: u64) -> Value {
        Value::Number(match form {
            dw::DW_FORM_addr | dw::DW_FORM_data8 => from.number(8),
            dw::DW_FORM_data1 | dw::DW_FORM_flag => from.number(1),
            dw::DW_FORM_data2 => from.number(2),
            dw::DW_FORM_data4 | dw::DW_FORM_sec_offset => from.number(4),
            dw::DW_FORM_ref4 => from.number(4) + unit,
            dw::DW_FORM_udata => from.unsigned(),
            dw::DW_FORM_flag_present => 1,
            dw::DW_FORM_strp => return Value::Text(Bytes::after(self.section(".debug_str"), from.number(4)).text()),
            dw::DW_FORM_line_strp => {
                return Value::Text(Bytes::after(self.section(".debug_line_str"), from.number(4)).text());
            }
            dw::DW_FORM_exprloc => {
                let size = from.unsigned();
                return Value::Bytes(from.take(usize::try_from(size).expect("64 bits")).to_vec());
            }
            form => panic!("the form {form}"),
        })
    }

    /// The abbreviations at `at`.
    fn abbreviations(&self, at: u64) -> HashMap<u64, Abbreviation> {
        let mut from = Bytes::after(self.section(".debug_abbrev"), at);
        let mut out = HashMap::new();
        let word = |from: &mut Bytes<'_>| u16::try_from(from.unsigned()).expect("16 bits");
        loop {
            let code = from.unsigned();
            if code == 0 {
                return out;
            }
            let (tag, children) = (dw::DwTag(word(&mut from)), from.byte() == 1);
            let mut attributes = Vec::new();
            loop {
                let (name, form) = (word(&mut from), word(&mut from));
                if (name, form) == (0, 0) {
                    break;
                }
                attributes.push((dw::DwAt(name), short(form)));
            }
            out.insert(code, (tag, children, attributes));
        }
    }

    /// The units of `.debug_info`.
    pub fn units(&self) -> Vec<Entry> {
        let all = self.section(".debug_info");
        let mut from = Bytes(all);
        let mut units = Vec::new();
        while !from.0.is_empty() {
            let start = (all.len() - from.0.len()) as u64;
            let size = usize::try_from(from.number(4)).expect("64 bits");
            let mut unit = Bytes(from.take(size));
            assert_eq!((unit.number(2), unit.byte(), unit.byte()), (5, dw::DW_UT_compile.0, 8));
            let abbreviations = self.abbreviations(unit.number(4));
            let end = start + 4 + size as u64;
            let mut stack: Vec<Entry> = Vec::new();
            loop {
                let at = end - unit.0.len() as u64;
                let code = unit.unsigned();
                let (entry, open) = if code == 0 {
                    (stack.pop().expect("an open entry"), false)
                } else {
                    let (tag, children, attributes) = &abbreviations[&code];
                    let attributes =
                        attributes.iter().map(|(name, form)| (*name, self.value(&mut unit, *form, start))).collect();
                    (Entry { at, tag: *tag, attributes, children: Vec::new() }, *children)
                };
                if open {
                    stack.push(entry);
                } else if let Some(parent) = stack.last_mut() {
                    parent.children.push(entry);
                } else {
                    units.push(entry);
                    break;
                }
            }
            assert!(unit.0.is_empty(), "bytes after the unit");
        }
        units
    }

    /// The parts of a list of `.debug_rnglists` or `.debug_loclists`: the start, the end and, in the second, the
    /// expression. Both use the same numbers for the kinds that the writer has.
    pub fn list(&self, section: &str, at: u64) -> Vec<(u64, u64, Vec<u8>)> {
        let mut from = Bytes::after(self.section(section), at);
        let start_length =
            if section == ".debug_rnglists" { dw::DW_RLE_start_length.0 } else { dw::DW_LLE_start_length.0 };
        let mut out = Vec::new();
        loop {
            let kind = from.byte();
            if kind == 0 {
                return out;
            }
            assert_eq!(kind, start_length, "a kind of {section}");
            let (start, length) = (from.number(8), from.unsigned());
            let size = if section == ".debug_rnglists" { 0 } else { from.unsigned() };
            out.push((start, start + length, from.take(usize::try_from(size).expect("64 bits")).to_vec()));
        }
    }

    /// The names of the files of the header of a line program.
    fn files(&self, from: &mut Bytes<'a>) -> Vec<String> {
        let mut last = Vec::new();
        // First the directories and then the files, both in the same form.
        for _ in 0..2 {
            let format: Vec<(u64, u16)> =
                (0..from.byte()).map(|_| (from.unsigned(), u16::try_from(from.unsigned()).expect("16 bits"))).collect();
            let mut entries = Vec::new();
            for _ in 0..from.unsigned() {
                let mut name = String::new();
                for (content, form) in &format {
                    if let Value::Text(text) = self.value(from, short(*form), 0) {
                        assert_eq!(*content, u64::from(dw::DW_LNCT_path.0));
                        name = text;
                    }
                }
                entries.push(name);
            }
            last = entries;
        }
        last
    }

    /// The rows of the line program at `at`.
    pub fn rows(&self, at: u64) -> Vec<Row> {
        let mut from = Bytes::after(self.section(".debug_line"), at);
        let size = usize::try_from(from.number(4)).expect("64 bits");
        let mut from = Bytes(from.take(size));
        assert_eq!((from.number(2), from.byte(), from.byte()), (5, 8, 0));
        from.number(4);
        assert_eq!((from.byte(), from.byte(), from.byte()), (1, 1, 1), "the instructions and the statements");
        let (base, range, first) = (i64::from(from.byte().cast_signed()), from.byte(), from.byte());
        from.take(usize::from(first) - 1);
        let files = self.files(&mut from);
        let mut rows = Vec::new();
        let new = (0_u64, 1_u64, 1_i64, 0_u64);
        let (mut address, mut file, mut line, mut column) = new;
        while !from.0.is_empty() {
            let code = from.byte();
            let mut row = false;
            if code >= first {
                let special = code - first;
                address += u64::from(special / range);
                line += base + i64::from(special % range);
                row = true;
            } else if code == 0 {
                let size = from.unsigned();
                match dw::DwLne(from.byte()) {
                    dw::DW_LNE_end_sequence => {
                        rows.push(Row { address, file: String::new(), line: 0, column: 0 });
                        (address, file, line, column) = new;
                    }
                    dw::DW_LNE_set_address => address = from.number(8),
                    other => panic!("{other} of {size} bytes"),
                }
            } else {
                match dw::DwLns(code) {
                    dw::DW_LNS_copy => row = true,
                    dw::DW_LNS_set_prologue_end => {}
                    dw::DW_LNS_advance_pc => address += from.unsigned(),
                    dw::DW_LNS_advance_line => line += from.signed(),
                    dw::DW_LNS_set_file => file = from.unsigned(),
                    dw::DW_LNS_set_column => column = from.unsigned(),
                    dw::DW_LNS_const_add_pc => address += u64::from((255 - first) / range),
                    other => panic!("{other}"),
                }
            }
            if row {
                let file = files[usize::try_from(file).expect("64 bits")].clone();
                rows.push(Row { address, file, line: line.cast_unsigned(), column });
            }
        }
        rows
    }
}

impl Entry {
    pub fn get(&self, name: dw::DwAt) -> Option<&Value> {
        self.attributes.iter().find(|(at, _)| *at == name).map(|(_, value)| value)
    }

    pub fn number(&self, name: dw::DwAt) -> u64 {
        match self.get(name) {
            Some(Value::Number(number)) => *number,
            other => panic!("{name} is {other:?} in {self:?}"),
        }
    }

    pub fn bytes(&self, name: dw::DwAt) -> &[u8] {
        match self.get(name) {
            Some(Value::Bytes(bytes)) => bytes,
            other => panic!("{name} is {other:?} in {self:?}"),
        }
    }

    pub fn name(&self) -> &str {
        match self.get(dw::DW_AT_name) {
            Some(Value::Text(name)) => name,
            _ => "",
        }
    }

    /// The child with this name.
    pub fn child(&self, name: &str) -> &Entry {
        self.children.iter().find(|child| child.name() == name).unwrap_or_else(|| panic!("{name} in {self:#?}"))
    }

    /// The entry of the type of `of`, an entry of this unit.
    pub fn type_of(&self, of: &Entry) -> &Entry {
        let at = of.number(dw::DW_AT_type);
        self.children.iter().find(|child| child.at == at).unwrap_or_else(|| panic!("the type of {of:?}"))
    }
}
