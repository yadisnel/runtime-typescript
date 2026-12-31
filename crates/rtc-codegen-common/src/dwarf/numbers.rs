//! What leads from the number in the header of an object to its type. A module compiles without the numbers, so it has
//! the types of the objects that it makes under a name that depends on nothing else, and the program object an
//! enumeration with the name of each number. The scripts of `toolchain/debug` read both.

use rt_abi::object::kind;
use rt_dwarf::LittleEndian;
use rt_dwarf::constants as dw;
use rt_dwarf::write::{AttributeValue, DwarfUnit, EndianVec, Sections};
use rt_object::write::Object;
use rtc_ir::{Module, Type};

use super::{ENCODING, PRODUCER, Section, write};
use crate::backend::CodegenError;
use crate::layout::{BuiltInLayout, ShapeLayout};
use crate::program::NAME;
use crate::shape_places::hash;
use crate::type_tables::{TypeTable, objects};

/// The enumeration with the numbers.
const NUMBERS: &str = "rt_types";
/// The bytes of the number of a type.
const NUMBER_SIZE: u64 = 4;
/// The keys of the types that the runtime makes. No type of a program has them.
const STRING: &str = "string";
const STRINGS: &str = "array<str>";

/// The name of the type `key`. The debuggers read `::` and `<` in a name as those of C++, and a key has them.
fn name(key: &str) -> String {
    format!("rt_type_{:032x}", hash(&[key.to_owned()]))
}

/// The name of the type of the objects of `ty`, when they have a header with its number.
pub(super) fn alias(module: &Module, ty: &Type) -> Option<String> {
    let key = match ty {
        Type::Struct(shape) => ShapeLayout::of(module, *shape).key,
        Type::Str => STRING.to_owned(),
        Type::Array(element) => BuiltInLayout::array(module, element).map_or_else(|| STRINGS.to_owned(), |own| own.key),
        Type::Promise(value) => BuiltInLayout::promise(module, value).key,
        _ => return None,
    };
    Some(name(&key))
}

/// The types of the objects that `module` makes, and those of the runtime that a program sees.
#[must_use]
pub fn made(module: &Module) -> Vec<Type> {
    let mut out: Vec<Type> = Vec::new();
    for ty in objects(module) {
        if !out.contains(&ty) && alias(module, &ty).is_some() {
            out.push(ty);
        }
    }
    if out.is_empty() {
        return out;
    }
    let of_runtime = [Type::Str, Type::array(Type::Str)].into_iter().filter(|ty| !out.contains(ty)).collect::<Vec<_>>();
    out.extend(of_runtime);
    out
}

/// Adds to the program object the numbers of the types of `table`.
///
/// # Errors
///
/// When a section does not fit in 4 GiB.
pub fn add_numbers(object: &mut Object<'_>, table: &TypeTable) -> Result<(), CodegenError> {
    let mut dwarf = DwarfUnit::new(ENCODING);
    let root = dwarf.unit.root();
    for (at, text) in [(dw::DW_AT_producer, PRODUCER), (dw::DW_AT_name, NAME)] {
        let text = AttributeValue::StringRef(dwarf.strings.add(text));
        dwarf.unit.get_mut(root).set(at, text);
    }
    dwarf.unit.get_mut(root).set(dw::DW_AT_language, AttributeValue::Language(dw::DW_LANG_C11));
    let numbers = dwarf.unit.add(root, dw::DW_TAG_enumeration_type);
    let text = AttributeValue::StringRef(dwarf.strings.add(NUMBERS));
    dwarf.unit.get_mut(numbers).set(dw::DW_AT_name, text);
    dwarf.unit.get_mut(numbers).set(dw::DW_AT_byte_size, AttributeValue::Udata(NUMBER_SIZE));
    let of_runtime = [(kind::STRING, STRING), (kind::ARRAY, STRINGS)];
    for (number, key) in of_runtime.into_iter().chain(table.types().map(|ty| (ty.id, &*ty.entry.key))) {
        let one = dwarf.unit.add(numbers, dw::DW_TAG_enumerator);
        let text = AttributeValue::StringRef(dwarf.strings.add(name(key)));
        dwarf.unit.get_mut(one).set(dw::DW_AT_name, text);
        dwarf.unit.get_mut(one).set(dw::DW_AT_const_value, AttributeValue::Udata(number.into()));
    }
    let failed = |message: String| CodegenError::new(NAME, message);
    let empty = Section { bytes: EndianVec::new(LittleEndian), relocations: Vec::new() };
    let mut sections = Sections::new(empty);
    dwarf.write(&mut sections).map_err(|error| failed(error.to_string()))?;
    write(object, &sections, &[]).map_err(|error| failed(error.to_string()))
}
