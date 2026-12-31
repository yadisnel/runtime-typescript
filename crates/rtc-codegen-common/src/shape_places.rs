//! The table with which `shape_index` finds the place of the shape of an object in a list (`contracts/program-object.md`):
//! one read of memory, whatever the length of the list. The code knows the list and its name; the ids, and so the table,
//! are known when the program is whole.

use std::collections::{BTreeMap, BTreeSet};

use rt_abi::object::kind;
use rtc_ir::{Module, Op};

use crate::backend::CodegenError;
use crate::layout::ShapeLayout;
use crate::program::NAME;
use crate::type_tables::{TypeFragment, TypeTable, runtime_errors};

/// Where the count of places is in the table, after the first id.
pub const COUNT: u32 = 4;
/// Where the places begin, each of two bytes.
pub const PLACES: u32 = 8;

/// The keys of `shapes`, of `module`.
pub fn keys(module: &Module, shapes: &[u32]) -> Vec<String> {
    shapes.iter().map(|shape| ShapeLayout::of(module, *shape).key).collect()
}

/// The symbol of the table of the list with `keys`: the same in every module with that list.
#[must_use]
pub fn name(keys: &[String]) -> String {
    format!("rt.places.{:032x}", hash(keys))
}

/// The hash of a list of keys, with a zero byte after each one.
pub(crate) fn hash(keys: &[String]) -> u128 {
    /// The offset and the prime of FNV-1a of 128 bits.
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let bytes = keys.iter().flat_map(|key| key.bytes().chain([0]));
    bytes.fold(OFFSET, |hash, byte| (hash ^ u128::from(byte)).wrapping_mul(PRIME))
}

/// The tables that the code of the modules with these fragments reads, by name.
///
/// # Errors
///
/// A list with a type that no module has, with too many, or with the name of another one.
pub fn tables(table: &TypeTable, fragments: &[&TypeFragment]) -> Result<BTreeMap<String, Vec<u8>>, CodegenError> {
    let mut lists: BTreeMap<String, &Vec<String>> = BTreeMap::new();
    for keys in fragments.iter().flat_map(|fragment| &fragment.lists) {
        let name = name(keys);
        if lists.get(&name).is_some_and(|known| *known != keys) {
            return Err(CodegenError::new(NAME, format!("two lists of shapes have the name {name}")));
        }
        lists.insert(name, keys);
    }
    lists.into_iter().map(|(name, keys)| Ok((name, places(table, keys)?))).collect()
}

/// The lists that the code of `module` looks for a shape in, by their keys.
pub(crate) fn lists_of(module: &Module) -> BTreeSet<Vec<String>> {
    let insts = module.functions.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts);
    let lists: BTreeSet<&[u32]> = insts
        .filter_map(|inst| if let Op::ShapeIndex { shapes, .. } = &inst.op { Some(&**shapes) } else { None })
        .collect();
    lists.into_iter().map(|shapes| keys(module, shapes)).collect()
}

/// The table of the list with `keys`: the first id it speaks of, how many it speaks of, and for each one its place in the
/// list, or the length of the list for none. One more place after them is for the ids it does not speak of.
fn places(table: &TypeTable, keys: &[String]) -> Result<Vec<u8>, CodegenError> {
    let wrong = |what: String| CodegenError::new(NAME, what);
    let none = u16::try_from(keys.len()).map_err(|_| wrong(format!("a list of {} shapes", keys.len())))?;
    let mut held: BTreeMap<u32, u16> = BTreeMap::new();
    for (place, key) in (0..none).zip(keys) {
        let ids = table.ids(key).ok_or_else(|| wrong(format!("no module has the type {key}")))?;
        for id in ids.chain(runtime_errors(key).into_iter().flatten()) {
            held.entry(id).or_insert(place);
        }
    }
    let first = held.keys().next().copied().unwrap_or(kind::FIRST_PROGRAM);
    let end = held.keys().next_back().map_or(first, |last| last + 1);
    let all = (first..end).map(|id| held.get(&id).copied().unwrap_or(none)).chain([none]);
    let start = [first, end - first].into_iter().flat_map(u32::to_le_bytes);
    Ok(start.chain(all.flat_map(u16::to_le_bytes)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::type_tables::TypeFragment;

    #[test]
    fn each_id_has_the_place_of_the_first_shape_of_the_list_that_it_is_of() {
        let text = "module \"m.ts\"\nfile \"m.ts\"\nshape 0 Animal { legs: i32 }\n\
                    shape 1 Dog extends 0 { legs: i32, name: str }\nshape 2 Point { x: f64 }\nshape 3 Zoo { size: i32 }\n";
        let module = rtc_ir::parser::parse(text).expect("the module");
        let table = TypeTable::join([&TypeFragment::of(&module).expect("its types")]).expect("a table");
        let of = |shapes: &[u32]| {
            let bytes = places(&table, &keys(&module, shapes)).expect("the places");
            let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("a word"));
            let places: Vec<u8> = bytes[PLACES as usize..].chunks(2).map(|place| place[0]).collect();
            (word(0) - kind::FIRST_PROGRAM, word(COUNT as usize), places)
        };
        assert_eq!(of(&[1, 0, 2]), (0, 3, vec![1, 0, 2, 3]));
        assert_eq!(of(&[0, 1]), (0, 2, vec![0, 0, 2]));
        assert_eq!(of(&[3, 1]), (1, 3, vec![1, 2, 0, 2]));
        assert_ne!(name(&keys(&module, &[0, 1])), name(&keys(&module, &[1, 0])));
    }
}
