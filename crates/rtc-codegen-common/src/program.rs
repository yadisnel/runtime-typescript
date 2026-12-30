//! The data of the program object (012 `contracts/program-object.md`): the ids of the types, their table and their vtables,
//! the constants of the modules, the settings and the function that answers a request.

use std::collections::BTreeSet;

use rtc_ir::{Inst, Op, Program};

use crate::backend::CodegenError;
use crate::constants::ConstantEntry;
use crate::data;
use crate::names::symbol;
use crate::objects::{ANY_PROMISE, FIRST_SLOT, SLOT_SIZE, SUPERCLASS};
use crate::type_tables::{NumberedType, TypeFragment, TypeTable};

/// The name of the program object.
pub const NAME: &str = "@program";
/// The alignment of the tables.
const TABLE_ALIGN: u64 = 8;
/// The setting of a program that shows its heap, which needs the names of its types (053 FR-013).
const PROFILES: &str = "observability.profiling=true";

/// A word of some data that is an address once the program is linked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// Where the word is.
    pub at: u32,
    /// The symbol it has the address of.
    pub symbol: String,
    /// What is added to that address.
    pub offset: i64,
    /// Whether the symbol is a function.
    pub is_function: bool,
}

/// Data that never changes, with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Its symbol.
    pub name: String,
    /// Its bytes, with zeros in the places of its addresses.
    pub bytes: Vec<u8>,
    /// Its alignment.
    pub align: u64,
    /// The section it goes to, when it is one of its own.
    pub section: Option<&'static str>,
    /// Its addresses.
    pub addresses: Vec<Address>,
}

impl Image {
    fn table(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self { name: name.into(), bytes, align: TABLE_ALIGN, section: None, addresses: Vec::new() }
    }
}

/// The data of `program`, whose modules have these fragments, joined in `table`.
///
/// # Errors
///
/// A constant of a type that no module has.
pub fn images(table: &TypeTable, program: &Program, fragments: &[&TypeFragment]) -> Result<Vec<Image>, CodegenError> {
    let mut out = Vec::new();
    for ty in table.types() {
        out.push(Image::table(format!("rt.type.{}", ty.entry.key), type_entry(ty.id, ty.span)));
        out.extend(vtable(ty));
    }
    let (first, count) = table.promises();
    out.push(Image::table(format!("rt.type.{ANY_PROMISE}"), type_entry(first, count)));
    // No object has a type that is only asked for: its entry has no ids.
    let absent = asked(program).into_iter().filter(|key| table.types().all(|ty| ty.entry.key != *key));
    out.extend(absent.map(|key| Image::table(format!("rt.type.{key}"), type_entry(0, 0))));
    // Nothing in the program object names the table: the runtime does.
    out.push(Image { section: Some(".rt_types"), ..Image::table("rt_program_types", table.encode()) });
    out.push(handler(program.handler.as_deref()));
    out.push(Image::table("rt_program_settings", settings(table, program)));
    for entry in fragments.iter().flat_map(|fragment| &fragment.constants) {
        out.push(constant(table, entry)?);
    }
    Ok(out)
}

/// The types of list and of promise that the code asks whether an object is of, by their keys.
fn asked(program: &Program) -> BTreeSet<String> {
    let blocks = program.modules.iter().flat_map(|module| &module.functions).flat_map(|function| &function.blocks);
    let key = |inst: &Inst| match &inst.op {
        Op::ArrayOf { element, .. } => Some(format!("array<{element}>")),
        Op::PromiseOf { value: Some(value), .. } => Some(format!("promise<{value}>")),
        _ => None,
    };
    blocks.flat_map(|block| &block.insts).filter_map(key).collect()
}

/// The contents of `rt.type.<key>`.
fn type_entry(id: u32, span: u32) -> Vec<u8> {
    [id.to_le_bytes(), span.to_le_bytes()].concat()
}

/// The settings, which the runtime reads as a C string, empty when the project says nothing.
fn settings(table: &TypeTable, program: &Program) -> Vec<u8> {
    let mut settings = program.settings.clone();
    if settings.lines().any(|line| line == PROFILES) {
        settings.extend(table.types().map(|ty| format!("type.{}={}\n", ty.id, ty.entry.key)));
    }
    settings.push('\0');
    settings.into_bytes()
}

/// `rt_program_handler`: the address of the function that answers a request, or zero.
fn handler(name: Option<&str>) -> Image {
    let address = |name| Address { at: 0, symbol: symbol(name), offset: 0, is_function: true };
    let addresses = name.map(address).into_iter().collect();
    Image { addresses, ..Image::table("rt_program_handler", vec![0; SLOT_SIZE as usize]) }
}

/// The vtable of a class: its id, the vtable of the superclass and its functions.
fn vtable(ty: &NumberedType) -> Option<Image> {
    let slots = ty.entry.vtable.as_ref()?;
    let mut bytes = vec![0; FIRST_SLOT as usize + slots.len() * SLOT_SIZE as usize];
    bytes[..size_of::<u32>()].copy_from_slice(&ty.id.to_le_bytes());
    let superclass = ty.entry.extends.as_ref().map(|class| Address {
        at: SUPERCLASS,
        symbol: format!("rt.vtable.{class}"),
        offset: 0,
        is_function: false,
    });
    let functions = (FIRST_SLOT..).step_by(SLOT_SIZE as usize).zip(slots).filter_map(|(at, function)| {
        Some(Address { at, symbol: symbol(function.as_ref()?), offset: 0, is_function: true })
    });
    let addresses = superclass.into_iter().chain(functions).collect();
    Some(Image { addresses, ..Image::table(format!("rt.vtable.{}", ty.entry.key), bytes) })
}

/// The objects of a constant of a module, with their type ids and their addresses.
fn constant(table: &TypeTable, entry: &ConstantEntry) -> Result<Image, CodegenError> {
    let mut bytes = entry.bytes.clone();
    for (at, key) in &entry.types {
        let id = table.id(key).ok_or_else(|| CodegenError::new(NAME, format!("no module has the type {key}")))?;
        // The type id is the low half of a header.
        let at = *at as usize;
        bytes[at..at + size_of::<u32>()].copy_from_slice(&id.to_le_bytes());
    }
    let own = entry.addresses.iter().map(|(at, target)| Address {
        at: *at,
        symbol: entry.name.clone(),
        offset: i64::from(*target),
        is_function: false,
    });
    let vtables = entry.vtables.iter().map(|(at, class)| Address {
        at: *at,
        symbol: format!("rt.vtable.{class}"),
        offset: 0,
        is_function: false,
    });
    let addresses = own.chain(vtables).collect();
    Ok(Image { name: entry.name.clone(), bytes, align: data::ALIGN, section: None, addresses })
}
