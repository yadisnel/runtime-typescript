//! The table of types: the size of each type and where its objects hold pointers. The compiler emits one
//! static entry per type and the program registers them before the cores start; each heap reads its own copy.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

use crate::heap::with_cell;
use crate::object::kind;

/// In a pointer offset: the slot may hold something that is not a pointer (the payload of a general union), or a
/// pointer into an object instead of to its start (the elements of an array). The collector looks such a value up in
/// the heap instead of trusting it.
pub const AMBIGUOUS: u32 = 1;
/// In the size of a type in the table of the compiler, whose objects take a multiple of 8 bytes: it is a list, an
/// array or a tuple.
pub const LIST: u32 = 1;
/// In the size of a type of that table, with [`LIST`]: it is an array of values whose type is not known.
pub const UNKNOWN_LIST: u32 = 2;
/// In the size of a type of that table: its objects are of the class `Error` of the program or of one that extends it.
pub const ERROR: u32 = 4;
/// How a place holds its values: a bit for each way, in the order of the tags of a general union
/// (`contracts/layouts.md`), from `boolean` in bit 0 to the closures in bit 12, and the two below.
pub const HELD_POINTER: u32 = 1 << 9;
/// A pointer to the digits.
pub const HELD_BIGINT: u32 = 1 << 10;
/// The code and what it captures.
pub const HELD_CLOSURE: u32 = 1 << 12;
/// The value, `null` or `undefined`, behind a tag.
pub const HELD_OPTIONAL: u32 = 1 << 16;
/// A general union.
pub const HELD_UNION: u32 = 1 << 17;
/// The place of the elements of an array of strings.
const STRING_PLACES: &[u32] = &[8, HELD_POINTER];
/// The first id a program or `rt-abi` can register.
const FIRST_FREE: u32 = kind::ERROR;
/// More types than a program has; it bounds the table.
const ID_END: u32 = 1 << 24;

/// The size and the pointer map of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeInfo {
    /// The bytes of an object, or of an element of an array.
    pub size: u32,
    /// The offsets of its pointers, each a multiple of 8, with [`AMBIGUOUS`] added where it applies.
    pub pointer_offsets: &'static [u32],
}

/// The types of the process, by id.
static REGISTERED: Mutex<Vec<Option<TypeInfo>>> = Mutex::new(Vec::new());
/// How many registrations there were, so that a heap knows when its copy is old.
static VERSION: AtomicU32 = AtomicU32::new(0);
/// The ids of the lists of the program, which follow one another: the first one and the one after the last.
static LISTS: [AtomicU32; 2] = [AtomicU32::new(u32::MAX), AtomicU32::new(0)];
/// The ids of the classes of errors of the program, as those of the lists.
static ERRORS: [AtomicU32; 2] = [AtomicU32::new(u32::MAX), AtomicU32::new(0)];
/// The id of the arrays of values whose type is not known; 0 in a program without them.
static UNKNOWN_LISTS: AtomicU32 = AtomicU32::new(kind::FREE);
/// The places of the types of the program, by id.
static PLACES: RwLock<BTreeMap<u32, &'static [u32]>> = RwLock::new(BTreeMap::new());

/// The built-in kinds, by id. Strings and arrays: the UTF-16 index and the elements. Continuations: the state struct
/// and the previous one; the state in an arena, which is not the heap's, does not count. Weak cells: the notice;
/// `weak.rs` reads the key and the value.
const BUILT_IN: [(u32, TypeInfo); 14] = [
    (kind::RAW, TypeInfo { size: 0, pointer_offsets: &[] }),
    (kind::STRING, TypeInfo { size: 32, pointer_offsets: &[24] }),
    (kind::ARRAY, TypeInfo { size: 32, pointer_offsets: &[0x18 | AMBIGUOUS] }),
    (kind::ELEMENTS, TypeInfo { size: 16, pointer_offsets: &[] }),
    (kind::BIGINT, TypeInfo { size: 16, pointer_offsets: &[] }),
    (kind::CONTINUATION, TypeInfo { size: 72, pointer_offsets: &[16, 24] }),
    (kind::POINTER, TypeInfo { size: 8, pointer_offsets: &[0] }),
    (kind::CLOSURE, TypeInfo { size: 16, pointer_offsets: &[8] }),
    (kind::UNION_16, TypeInfo { size: 16, pointer_offsets: &[8 | AMBIGUOUS] }),
    (kind::UNION_24, TypeInfo { size: 24, pointer_offsets: &[8 | AMBIGUOUS, 16 | AMBIGUOUS] }),
    (kind::DYNAMIC, TypeInfo { size: 32, pointer_offsets: &[8, 16, 24] }),
    (kind::SYMBOL, TypeInfo { size: 16, pointer_offsets: &[8] }),
    (kind::WEAK_CELL, TypeInfo { size: 32, pointer_offsets: &[24] }),
    (kind::MATCH, TypeInfo { size: 40, pointer_offsets: &[0x18 | AMBIGUOUS, 32] }),
];

impl TypeInfo {
    /// Registers a type before any object of it exists. Registering the same entry again changes nothing.
    ///
    /// # Panics
    ///
    /// When `type_id` is of a built-in kind, or registered with another entry, or a pointer is not at a multiple of 8
    /// inside the object: the table of the compiler is wrong.
    pub fn register(type_id: u32, size: u32, pointer_offsets: &'static [u32]) {
        assert!((FIRST_FREE..ID_END).contains(&type_id), "type id {type_id} is out of range");
        let inside = |offset: &u32| (offset & !AMBIGUOUS).is_multiple_of(8) && (offset & !AMBIGUOUS) + 8 <= size;
        assert!(pointer_offsets.iter().all(inside), "type {type_id} has a pointer outside its {size} bytes");
        let info = Self { size, pointer_offsets };
        let mut table = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
        let at = type_id as usize;
        if table.len() <= at {
            table.resize(at + 1, None);
        }
        let same = table[at].is_none_or(|known| known == info);
        assert!(same, "type {type_id} is registered twice with different maps");
        table[at] = Some(info);
        VERSION.fetch_add(1, Ordering::Release);
    }

    /// Registers every type of a table of the compiler (the section `.rt_types`): the number of types and, for each one,
    /// its id, its size with [`LIST`] added to that of a list, and [`UNKNOWN_LIST`] and [`ERROR`] when they apply, the
    /// number of its pointers and their offsets, and the number of words of its places and those words, which
    /// [`TypeInfo::places`] gives; all of them 32-bit words. The ids of the lists follow one another, and so do those of the
    /// errors.
    ///
    /// # Panics
    ///
    /// As [`TypeInfo::register`], and when the table ends before its last type does.
    pub fn register_table(table: &'static [u32]) {
        let (count, mut rest) = table.split_first().expect("a table of types starts with their number");
        for _ in 0..*count {
            let ([id, size, pointers], after) = rest.split_first_chunk().expect("the table of types is cut");
            let (offsets, after) = after.split_at(*pointers as usize);
            let (count, words) = after.split_first().expect("the table of types is cut");
            let (places, after) = words.split_at(*count as usize);
            Self::register(*id, size & !(LIST | UNKNOWN_LIST | ERROR), offsets);
            PLACES.write().unwrap_or_else(PoisonError::into_inner).insert(*id, places);
            for (mark, [first, end]) in [(LIST, &LISTS), (ERROR, &ERRORS)] {
                if size & mark != 0 {
                    first.fetch_min(*id, Ordering::Relaxed);
                    end.fetch_max(id + 1, Ordering::Relaxed);
                }
            }
            if size & UNKNOWN_LIST != 0 {
                UNKNOWN_LISTS.store(*id, Ordering::Relaxed);
            }
            rest = after;
        }
    }

    /// Whether the objects of a type are arrays or tuples.
    #[must_use]
    pub fn is_list(type_id: u32) -> bool {
        let of_program = LISTS[0].load(Ordering::Relaxed)..LISTS[1].load(Ordering::Relaxed);
        matches!(type_id, kind::ARRAY | kind::MATCH) || of_program.contains(&type_id)
    }

    /// Whether the objects of a type of the program are errors.
    #[must_use]
    pub fn is_error(type_id: u32) -> bool {
        (ERRORS[0].load(Ordering::Relaxed)..ERRORS[1].load(Ordering::Relaxed)).contains(&type_id)
    }

    /// Whether the objects of a type are arrays of values whose type is not known.
    #[must_use]
    pub fn is_unknown_list(type_id: u32) -> bool {
        Self::unknown_list() == Some(type_id)
    }

    /// What the objects of a type have in each place. For an array, the bytes of an element and how it is held; for a
    /// tuple and an object with fields, a 0, and then the offset of each one in the object and how it is held. Empty for
    /// a promise and for the types that are not of the program.
    #[must_use]
    pub fn places(type_id: u32) -> &'static [u32] {
        if matches!(type_id, kind::ARRAY | kind::MATCH) {
            return STRING_PLACES;
        }
        PLACES.read().unwrap_or_else(PoisonError::into_inner).get(&type_id).copied().unwrap_or(&[])
    }

    /// The type of the arrays of values whose type is not known, when the program has it.
    #[must_use]
    pub fn unknown_list() -> Option<u32> {
        Some(UNKNOWN_LISTS.load(Ordering::Relaxed)).filter(|id| *id != kind::FREE)
    }

    /// The entry of a type, from the copy of the current core.
    ///
    /// # Panics
    ///
    /// When the type is not registered or the core has no heap.
    #[must_use]
    pub fn of(type_id: u32) -> Self {
        with_cell(|cell| {
            let types = &mut cell.collector.borrow_mut().types;
            types.refresh();
            types.get(type_id)
        })
    }
}

/// A heap's copy of the table.
#[derive(Debug, Default)]
pub(crate) struct Types {
    list: Vec<Option<TypeInfo>>,
    version: Option<u32>,
}

impl Types {
    /// Copies the table when types were registered since the last copy.
    pub(crate) fn refresh(&mut self) {
        let version = VERSION.load(Ordering::Acquire);
        if self.version == Some(version) {
            return;
        }
        self.list.clone_from(&REGISTERED.lock().unwrap_or_else(PoisonError::into_inner));
        self.list.resize(self.list.len().max(FIRST_FREE as usize), None);
        for (id, info) in BUILT_IN {
            self.list[id as usize] = Some(info);
        }
        self.version = Some(version);
    }

    /// The entry of a type.
    pub(crate) fn find(&self, type_id: u32) -> Option<TypeInfo> {
        self.list.get(type_id as usize).copied().flatten()
    }

    /// The entry of the type of a live object.
    pub(crate) fn get(&self, type_id: u32) -> TypeInfo {
        self.find(type_id).unwrap_or_else(|| panic!("rt: an object has the type {type_id}, which is not registered"))
    }
}
