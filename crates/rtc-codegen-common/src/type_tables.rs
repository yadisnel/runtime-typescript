//! The types of a program (`contracts/program-object.md`): each module gives a fragment, and joining the
//! fragments numbers the types.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use rt_abi::error::ErrorClass;
use rt_abi::object::kind::FIRST_PROGRAM;
use rt_abi::{ERROR, LIST, UNKNOWN_LIST};
use rtc_ir::{Inst, Module, Op, Type, UNKNOWN_ARRAY};

use crate::constants::ConstantEntry;
use crate::layout::{BuiltInLayout, ShapeLayout, ValueLayout};
use crate::shape_places::lists_of;

/// Whether `key` is that of a tuple or of an array. The key of a class ends in its fields, also when the class is a
/// generic one named `array`.
fn is_list(key: &str) -> bool {
    key.starts_with("@tuple.") || (key.starts_with("array<") && key.ends_with('>'))
}

/// What the key of the class `Error` starts with, which every class of errors extends.
const ERROR_ROOT: &str = "@error.Error{";

/// What the size of the type `key` says besides its bytes, but for an error.
fn size_marks(key: &str) -> u32 {
    let unknown = if key == UNKNOWN_ARRAY { UNKNOWN_LIST } else { 0 };
    unknown | if is_list(key) { LIST } else { 0 }
}

/// Whether `key` is that of a promise.
fn is_promise(key: &str) -> bool {
    key.starts_with("promise<") && key.ends_with('>')
}

/// What a module gives to the program object: its types, its bindings and what its code asks for there. The cache
/// keeps the program object by the fragments, so all that it takes from the code of a module is here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeFragment {
    /// The types it names.
    pub types: Vec<TypeEntry>,
    /// The module bindings it declares.
    pub globals: Vec<GlobalEntry>,
    /// The objects that it has made already.
    pub constants: Vec<ConstantEntry>,
    /// The types of list and of promise that its code asks whether an object is of, by their keys.
    pub asked: BTreeSet<String>,
    /// The lists that its code looks for the shape of an object in, by the keys of the shapes.
    pub lists: BTreeSet<Vec<String>>,
}

/// A type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeEntry {
    /// Its name in the whole program.
    pub key: String,
    /// The key of the superclass.
    pub extends: Option<String>,
    /// The bytes of an object.
    pub size: u32,
    /// The offsets of its pointers, as the collector takes them.
    pub pointers: Vec<u32>,
    /// What it has in each place, as the runtime reads it; empty for a promise.
    pub places: Vec<u32>,
    /// The functions of its vtable, when it has one; none for an abstract method.
    pub vtable: Option<Vec<Option<String>>>,
}

/// A module binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalEntry {
    /// Its symbol.
    pub name: String,
    /// The offsets of its pointers, as the collector takes them.
    pub pointers: Vec<u32>,
}

impl TypeFragment {
    /// The fragment of `module`.
    ///
    /// # Errors
    ///
    /// A constant of the module that has no bytes.
    pub fn of(module: &Module) -> Result<Self, String> {
        let shapes = (0..).zip(&module.shapes).map(|(id, shape)| {
            let layout = ShapeLayout::of(module, id);
            let slots = shape.vtable.map(|v| &module.vtables[v as usize].slots);
            TypeEntry {
                extends: shape.extends.map(|parent| ShapeLayout::of(module, parent).key),
                size: layout.size,
                pointers: layout.pointers(),
                places: field_places(&layout),
                vtable: slots.map(|slots| slots.iter().map(|slot| slot.function.clone()).collect()),
                key: layout.key,
            }
        });
        let built_in = objects(module).into_iter().filter_map(|ty| match ty {
            Type::Array(element) => BuiltInLayout::array(module, &element),
            Type::Promise(value) => Some(BuiltInLayout::promise(module, &value)),
            _ => None,
        });
        let built_in = built_in.map(|BuiltInLayout { key, size, pointers, places }| TypeEntry {
            key,
            extends: None,
            size,
            pointers,
            places,
            vtable: None,
        });
        let mut types: Vec<TypeEntry> = shapes.chain(built_in).collect();
        types.sort_by(|a, b| a.key.cmp(&b.key));
        types.dedup();
        let own = module.globals.iter().filter(|g| !g.external).map(|g| GlobalEntry {
            name: g.name.clone(),
            pointers: ValueLayout::of(module, &g.ty).pointers(0).collect(),
        });
        let constants = (0..).zip(&module.constants).map(|(id, constant)| ConstantEntry::new(module, id, constant));
        let constants = constants.collect::<Result<_, _>>()?;
        Ok(Self { types, globals: own.collect(), constants, asked: asked(module), lists: lists_of(module) })
    }
}

fn asked(module: &Module) -> BTreeSet<String> {
    let insts = module.functions.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts);
    let key = |inst: &Inst| match &inst.op {
        Op::ArrayOf { element, .. } => Some(format!("array<{element}>")),
        Op::PromiseOf { value: Some(value), .. } => Some(format!("promise<{value}>")),
        _ => None,
    };
    insts.filter_map(key).collect()
}

/// The places of the fields of a shape, as the runtime reads them.
fn field_places(layout: &ShapeLayout) -> Vec<u32> {
    [0].into_iter().chain(layout.fields.iter().flat_map(|field| [field.offset, field.value.held()])).collect()
}

/// The types of the objects without a shape that a module makes or tells apart in a union.
#[must_use]
pub fn objects(module: &Module) -> Vec<Type> {
    let insts = module.functions.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts);
    let made = insts.filter_map(|inst| match &inst.op {
        Op::Alloc { ty, .. } => Some(ty.clone()),
        Op::PromiseNew { ty, .. } => Some(Type::promise(ty.clone())),
        Op::Convert { ty, .. } if module.is_made_by_runtime(ty) => Some(ty.clone()),
        _ => None,
    });
    let constant = module.constants.iter().flat_map(|constant| &constant.objects).map(|object| object.ty.clone());
    made.chain(constant).chain(module.unions.iter().flatten().cloned()).collect()
}

/// A type with its ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedType {
    /// Its id; those of its subclasses come right after it.
    pub id: u32,
    /// How many ids it and its subclasses take.
    pub span: u32,
    /// The type.
    pub entry: TypeEntry,
}

/// The types of a program, by key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeTable {
    types: BTreeMap<String, NumberedType>,
}

impl TypeTable {
    /// Joins the fragments of the modules.
    ///
    /// # Errors
    ///
    /// The key of a type two modules describe in different ways, or whose superclass no module describes.
    pub fn join<'a>(fragments: impl IntoIterator<Item = &'a TypeFragment>) -> Result<Self, String> {
        let mut entries: BTreeMap<&str, &TypeEntry> = BTreeMap::new();
        for entry in fragments.into_iter().flat_map(|fragment| &fragment.types) {
            let known = entries.entry(&entry.key).or_insert(entry);
            if *known != entry {
                return Err(format!("the modules disagree about the type {}", entry.key));
            }
        }
        let mut children: BTreeMap<Option<&str>, Vec<&TypeEntry>> = BTreeMap::new();
        for entry in entries.values() {
            if entry.extends.as_deref().is_some_and(|parent| !entries.contains_key(parent)) {
                return Err(format!("no module has the superclass of {}", entry.key));
            }
            children.entry(entry.extends.as_deref()).or_default().push(entry);
        }
        let mut table = Self::default();
        // The promises and then the lists go last, so that the ids of each kind follow one another.
        let mut roots: Vec<&TypeEntry> = children.get(&None).into_iter().flatten().copied().collect();
        roots.sort_by_key(|root| (is_list(&root.key), is_promise(&root.key)));
        for root in roots {
            table.number(root, &children);
        }
        Ok(table)
    }

    /// Gives `entry` the next id and its subclasses those after it.
    fn number(&mut self, entry: &TypeEntry, children: &BTreeMap<Option<&str>, Vec<&TypeEntry>>) {
        let next = |table: &Self| FIRST_PROGRAM + u32::try_from(table.types.len()).unwrap_or(u32::MAX);
        let id = next(self);
        self.types.insert(entry.key.clone(), NumberedType { id, span: 1, entry: entry.clone() });
        for child in children.get(&Some(&*entry.key)).into_iter().flatten() {
            self.number(child, children);
        }
        let span = next(self) - id;
        if let Some(own) = self.types.get_mut(&entry.key) {
            own.span = span;
        }
    }

    /// The first id of the promises and how many there are.
    #[must_use]
    pub fn promises(&self) -> (u32, u32) {
        let ids = self.types.values().filter(|ty| is_promise(&ty.entry.key)).map(|ty| ty.id);
        ids.clone().min().map_or((0, 0), |first| (first, u32::try_from(ids.count()).unwrap_or(u32::MAX)))
    }

    /// The id of the type `key`.
    #[must_use]
    pub fn id(&self, key: &str) -> Option<u32> {
        self.types.get(key).map(|ty| ty.id)
    }

    /// The ids of the type `key` and of its subclasses.
    #[must_use]
    pub fn ids(&self, key: &str) -> Option<Range<u32>> {
        self.types.get(key).map(|ty| ty.id..ty.id + ty.span)
    }

    /// The types, in the order of their keys.
    pub fn types(&self) -> impl Iterator<Item = &NumberedType> {
        self.types.values()
    }

    /// The section `.rt_types`: 32-bit words, as `TypeInfo::register_table` of `rt-gc` reads them.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let count = |length: usize| u32::try_from(length).unwrap_or(u32::MAX);
        let mut types: Vec<&NumberedType> = self.types.values().collect();
        types.sort_by_key(|ty| ty.id);
        let roots = types.iter().filter(|ty| ty.entry.key.starts_with(ERROR_ROOT));
        let errors: Vec<Range<u32>> = roots.map(|root| root.id..root.id + root.span).collect();
        let words = types.iter().flat_map(|ty| {
            let TypeEntry { key, size, pointers, places, .. } = &ty.entry;
            let error = if errors.iter().any(|ids| ids.contains(&ty.id)) { ERROR } else { 0 };
            [ty.id, size | size_marks(key) | error, count(pointers.len())]
                .into_iter()
                .chain(pointers.iter().copied())
                .chain([count(places.len())])
                .chain(places.iter().copied())
        });
        [count(types.len())].into_iter().chain(words).flat_map(u32::to_le_bytes).collect()
    }
}

/// The ids of the errors that the runtime makes of the class `key`, one of the error classes, or of a subclass: the
/// runtime has ids of its own for them (`contracts/layouts.md`).
#[must_use]
pub fn runtime_errors(key: &str) -> Option<Range<u32>> {
    let name = key.strip_prefix("@error.")?.split('{').next()?;
    let class = ErrorClass::ALL.into_iter().find(|class| class.name() == name)?;
    let first = class.type_id();
    let last = if class == ErrorClass::Error { ErrorClass::Suppressed.type_id() } else { first };
    Some(first..last + 1)
}

#[cfg(test)]
mod tests {
    use rtc_ir::parser::parse;

    use super::{ERROR, LIST, TypeFragment, TypeTable, UNKNOWN_ARRAY, UNKNOWN_LIST, runtime_errors};

    fn fragment(text: &str) -> TypeFragment {
        TypeFragment::of(&parse(&format!("module \"m.ts\"\nfile \"m.ts\"\n{text}")).expect("a module"))
            .expect("a fragment")
    }

    const TREE: &str = "shape 0 A { x: f64 }\nshape 1 C extends 0 { x: f64 }\nshape 2 B extends 0 { x: f64, y: str }\n\
                        shape 3 D extends 1 { x: f64 }\nglobal 0 @m.ts#a: str\nglobal 1 extern @n.ts#b: str\n";

    #[test]
    fn another_question_about_a_list_gives_another_fragment() {
        let with =
            |code: &str| fragment(&format!("fn @f(v0: ptr) -> void span(m.ts:1:1) {{\nblock0:\n{code}    return\n}}"));
        let (none, one) = (with(""), with("    v1 = array_of v0, \"f64\"\n"));
        assert_eq!(none.types, one.types, "it makes no list");
        assert_ne!(none.encode(), one.encode(), "the cache gives the program object by them");
        assert_eq!(one.asked.into_iter().collect::<Vec<_>>(), ["array<f64>"]);
    }

    #[test]
    fn another_list_of_shapes_gives_another_fragment() {
        let with = |shapes: &str| {
            let code = format!("    v1 = shape_index v0, [{shapes}]\n    return\n");
            fragment(&format!("{TREE}fn @f(v0: ptr) -> void span(m.ts:1:1) {{\nblock0:\n{code}}}"))
        };
        let (one, other) = (with("struct<0>, struct<1>"), with("struct<1>, struct<0>"));
        assert_eq!(one.types, other.types);
        assert_ne!(one.encode(), other.encode(), "the cache gives the program object by them");
    }

    #[test]
    fn a_class_comes_before_its_subclasses() {
        let own = fragment(TREE);
        assert_eq!(own.globals.iter().map(|g| (&*g.name, &*g.pointers)).collect::<Vec<_>>(), [("m.ts#a", &[0][..])]);
        let other = fragment("shape 0 A { x: f64 }\nshape 1 cell { value: str }\n");
        let table = TypeTable::join([&other, &own]).expect("a table");
        let ids: Vec<(&str, u32, u32)> = table.types().map(|t| (&*t.entry.key, t.id, t.span)).collect();
        let expected =
            [("A{f64}", 256, 4), ("B{f64,str}", 257, 1), ("C{f64}", 258, 2), ("D{f64}", 259, 1), ("cell{str}", 260, 1)];
        assert_eq!(ids, expected);
        assert_eq!(TypeTable::join([&own, &other]), Ok(table), "the order of the modules changes nothing");
    }

    #[test]
    fn the_table_is_the_one_the_collector_registers() {
        let table = TypeTable::join([&fragment("shape 0 cell { value: str }\nshape 1 box { n: f64 }\n")]);
        let bytes = table.expect("a table").encode();
        let words: Vec<u32> = bytes.as_chunks().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
        assert_eq!(words, [2, 256, 16, 0, 3, 0, 8, 256, 257, 16, 1, 8, 3, 0, 8, 512]);
    }

    #[test]
    fn each_type_of_array_and_of_promise_is_a_type_of_the_program() {
        let made = "shape 0 Point { x: f64 }\nunion 0 = array<f64> | array<struct<0>> | array<str> | promise<str>\n\
                    fn @f() -> void span(m.ts:1:1) {\nblock0:\n    v0 = iconst.i64 0\n    \
                    v1 = alloc_heap array<array<str>>, v0\n    v2 = promise_new.heap struct<0>\n    return\n}\n";
        let table = TypeTable::join([&fragment(made)]).expect("a table");
        let types: Vec<(&str, u32, &[u32])> =
            table.types().map(|t| (&*t.entry.key, t.entry.size, &*t.entry.pointers)).collect();
        let expected: [(&str, u32, &[u32]); 6] = [
            ("Point{f64}", 16, &[]),
            ("array<Point>", 32, &[25]),
            ("array<array<str>>", 32, &[25]),
            ("array<f64>", 32, &[25]),
            ("promise<Point>", 40, &[16, 24, 32]),
            ("promise<str>", 40, &[16, 24, 32]),
        ];
        assert_eq!(types, expected);
    }

    #[test]
    fn the_lists_go_last_and_their_size_says_what_they_are() {
        let text = "shape 0 \"@tuple.f64\" { 0: f64 }\nshape 1 \"@object.1\" { n: f64 }\nshape 2 \"array<f64>\" { n: f64 }\n\
                    union 0 = array<f64> | promise<f64>\n";
        let table = TypeTable::join([&fragment(text)]).expect("a table");
        let mut ids: Vec<(u32, &str)> = table.types().map(|t| (t.id, &*t.entry.key)).collect();
        ids.sort_unstable();
        let expected = ["@object.1{f64}", "array<f64>{f64}", "promise<f64>", "@tuple.f64{f64}", "array<f64>"];
        assert_eq!((table.promises(), TypeTable::default().promises()), ((258, 1), (0, 0)));
        assert_eq!(ids, (256..).zip(expected).collect::<Vec<_>>());
        let bytes = table.encode();
        let words: Vec<u32> = bytes.as_chunks().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
        assert_eq!(words[words.len() - 14..], [259, 16 | LIST, 0, 3, 0, 8, 256, 260, 32 | LIST, 1, 25, 2, 8, 256]);
        assert_eq!(words[..8], [5, 256, 16, 0, 3, 0, 8, 256]);
        assert_eq!(words[15..22], [258, 40, 2, 16, 24, 0, 259], "a promise has no places");
    }

    #[test]
    fn the_array_of_unknown_values_is_marked() {
        let text = "union 0 = bigint | closure<(rawptr) -> void> | f64 | i1 | i64 | ptr | str | symbol | u64 | null | \
                    undefined\n\
                    union 1 = array<union<0>> | array<f64>\n";
        let table = TypeTable::join([&fragment(text)]).expect("a table");
        let marked = |key: &str| {
            let bytes = table.encode();
            let words: Vec<u32> = bytes.as_chunks().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
            let id = table.types().find(|ty| ty.entry.key == key).expect("a type").id;
            let at = words.iter().position(|word| *word == id).expect("an entry");
            words[at + 1]
        };
        assert_eq!((marked(UNKNOWN_ARRAY), marked("array<f64>")), (32 | LIST | UNKNOWN_LIST, 32 | LIST));
    }

    #[test]
    fn the_classes_of_errors_are_marked() {
        let text = "shape 0 \"@error.Error\" { name: str }\nshape 1 \"@object.4\" extends 0 { name: str }\n\
                    shape 2 \"@object.5\" { name: str }\n";
        let bytes = TypeTable::join([&fragment(text)]).expect("a table").encode();
        let words: Vec<u32> = bytes.as_chunks().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
        let marked: Vec<(u32, u32)> = words[1..].chunks(8).map(|ty| (ty[0], ty[1])).collect();
        assert_eq!(marked, [(256, 16 | ERROR), (257, 16 | ERROR), (258, 16)]);
    }

    #[test]
    fn an_error_class_has_the_ids_of_the_runtime_too() {
        assert_eq!(runtime_errors("@error.Error{ptr}"), Some(16..25));
        assert_eq!(runtime_errors("@error.RangeError{ptr}"), Some(18..19));
        assert_eq!(runtime_errors("@error.Other{ptr}"), None);
        assert_eq!(runtime_errors("RangeError{ptr}"), None);
    }

    #[test]
    fn modules_that_disagree_are_an_error() {
        let vtable = |f: &str| {
            fragment(&format!(
                "shape 0 A vtable 0 {{ }}\nvtable 0 {{ m(struct<0>) -> void = @{f} }}\ndeclare @{f}(struct<0>) -> void\n"
            ))
        };
        let joined = TypeTable::join([&vtable("f"), &vtable("g")]);
        assert_eq!(joined, Err("the modules disagree about the type A{}".to_owned()));
    }
}
