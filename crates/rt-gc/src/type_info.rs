//! The table of types (FR-004): the size of each type and where its objects hold pointers. The compiler emits one
//! static entry per type and the program registers them before the cores start; each heap reads its own copy.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::heap::with_cell;
use crate::object::kind;

/// In a pointer offset: the slot may hold something that is not a pointer (the payload of a general union), or a
/// pointer into an object instead of to its start (the elements of an array). The collector looks such a value up in
/// the heap instead of trusting it.
pub const AMBIGUOUS: u32 = 1;
/// In the size of a type in the table of the compiler, whose objects take a multiple of 8 bytes: it is a list, an
/// array or a tuple.
pub const LIST: u32 = 1;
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

/// The built-in kinds, by id. Strings and arrays: the UTF-16 index and the elements. Continuations: the state struct
/// and the previous one; the state in an arena, which is not the heap's, does not count.
const BUILT_IN: [(u32, TypeInfo); 10] = [
    (kind::RAW, TypeInfo { size: 0, pointer_offsets: &[] }),
    (kind::STRING, TypeInfo { size: 32, pointer_offsets: &[24] }),
    (kind::ARRAY, TypeInfo { size: 32, pointer_offsets: &[0x18 | AMBIGUOUS] }),
    (kind::ELEMENTS, TypeInfo { size: 16, pointer_offsets: &[] }),
    (kind::BIGINT, TypeInfo { size: 16, pointer_offsets: &[] }),
    (kind::CONTINUATION, TypeInfo { size: 48, pointer_offsets: &[16, 24] }),
    (kind::POINTER, TypeInfo { size: 8, pointer_offsets: &[0] }),
    (kind::CLOSURE, TypeInfo { size: 16, pointer_offsets: &[8] }),
    (kind::UNION_16, TypeInfo { size: 16, pointer_offsets: &[8 | AMBIGUOUS] }),
    (kind::UNION_24, TypeInfo { size: 24, pointer_offsets: &[8 | AMBIGUOUS, 16 | AMBIGUOUS] }),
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
    /// its id, its size with [`LIST`] added to that of a list, the number of its pointers and their offsets, all of
    /// them 32-bit words. The ids of the lists follow one another.
    ///
    /// # Panics
    ///
    /// As [`TypeInfo::register`], and when the table ends before its last type does.
    pub fn register_table(table: &'static [u32]) {
        let (count, mut rest) = table.split_first().expect("a table of types starts with their number");
        for _ in 0..*count {
            let ([id, size, pointers], after) = rest.split_first_chunk().expect("the table of types is cut");
            let (offsets, after) = after.split_at(*pointers as usize);
            Self::register(*id, size & !LIST, offsets);
            if size & LIST != 0 {
                LISTS[0].fetch_min(*id, Ordering::Relaxed);
                LISTS[1].fetch_max(id + 1, Ordering::Relaxed);
            }
            rest = after;
        }
    }

    /// Whether the objects of a type are arrays or tuples.
    #[must_use]
    pub fn is_list(type_id: u32) -> bool {
        let of_program = LISTS[0].load(Ordering::Relaxed)..LISTS[1].load(Ordering::Relaxed);
        type_id == kind::ARRAY || of_program.contains(&type_id)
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
