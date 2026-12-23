//! The copy of a constant (015 FR-006).

use std::ptr::null_mut;

use rt_abi::array::Array;
use rt_abi::constant_entry::rt_constant_copy;
use rt_gc::header::{Header, Region};
use rt_gc::object::{Elements, header, kind};
use rt_gc::{CollectKind, GcParams, Heap, TypeInfo};

use crate::common::Core;

const NODE: u32 = 710;
const NODES: u32 = 711;
const NODE_SIZE: u32 = 32;

/// An object with a number, a pointer to a text, which stays shared, and one to an array of nodes.
#[repr(C)]
struct Node {
    header: Header,
    number: u64,
    text: *mut u8,
    nodes: *mut Array,
}

/// A node, an array with the same node twice, and the text.
#[repr(C, align(16))]
struct Constant {
    node: Node,
    array: Array,
    buffer: Elements,
    items: [*mut Node; 2],
    text: [u64; 2],
}

/// The map of [`Constant`]: three objects, the array of the node, the elements of the array and the two nodes in them.
const MAP: [i32; 23] = [3, 0, 32, 32, 32, 64, 32, 0, 24, 1, 0, 1, 24, 2, 16, 2, 16, 0, 0, 2, 24, 0, 0];

/// The constant, whose pointers [`linked`] writes once it is in its place.
fn constant() -> Constant {
    TypeInfo::register(NODE, NODE_SIZE, &[16, 24]);
    TypeInfo::register(NODES, 32, &[0x18 | rt_gc::type_info::AMBIGUOUS]);
    let array = |length: i64| Array { header: Header::immortal(NODES), length, capacity: length, elements: null_mut() };
    let buffer = Elements { header: Header::immortal(kind::ELEMENTS), elem_type: kind::POINTER, elem_size: 8 };
    let node = Node { header: Header::immortal(NODE), number: 7, text: null_mut(), nodes: null_mut() };
    let text = [Header::immortal(kind::RAW).bits(), 5];
    Constant { node, array: array(2), buffer, items: [null_mut(); 2], text }
}

fn linked(made: &mut Constant) {
    let first = &raw mut made.node;
    made.items = [first; 2];
    made.array.elements = (&raw mut made.items).cast();
    made.node.nodes = &raw mut made.array;
    made.node.text = (&raw mut made.text).cast();
}

/// The copy of `constant`.
fn copied(constant: &mut Constant) -> *mut Node {
    let mut words = MAP;
    let length = i64::try_from(words.len()).expect("a length");
    let mut map =
        Array { header: Header::immortal(NODES), length, capacity: length, elements: words.as_mut_ptr().cast() };
    // SAFETY: a constant and its map.
    unsafe { rt_constant_copy((&raw mut *constant).cast(), (&raw mut map).cast()).cast() }
}

/// Checks that `node` is a copy of `constant` in the heap with the same shape.
fn check(node: *mut Node, constant: &Constant) {
    // SAFETY: a live copy.
    unsafe {
        assert_eq!(header(std::ptr::NonNull::new(node).expect("a node").cast()).region(), Region::Heap);
        assert_ne!(node.cast_const(), &raw const constant.node);
        assert_eq!((*node).number, 7);
        assert_eq!((*node).text.cast_const(), (&raw const constant.text).cast(), "nothing writes a text");
        let array = (*node).nodes;
        assert_ne!(array.cast_const(), &raw const constant.array);
        assert_eq!(((*array).length, (*array).capacity), (2, 2));
        let items = (&raw const (*array).elements).cast::<*const *mut Node>().read();
        assert_eq!([items.read(), items.add(1).read()], [node; 2]);
        let buffer = (*array).buffer().expect("a buffer").as_ref();
        assert_eq!((buffer.header.region(), buffer.elem_type, buffer.elem_size), (Region::Heap, kind::POINTER, 8));
    }
}

#[test]
fn each_copy_has_its_own_objects() {
    let _core = Core::with(64 << 20, GcParams { stress: true, ..GcParams::default() });
    let mut constant = constant();
    linked(&mut constant);
    let first = copied(&mut constant);
    let _first = Heap::root(std::ptr::NonNull::new(first.cast()).expect("a node"));
    // SAFETY: a live copy.
    unsafe { (*first).number = 8 };
    let second = copied(&mut constant);
    let _second = Heap::root(std::ptr::NonNull::new(second.cast()).expect("a node"));
    assert_ne!(first, second);
    Heap::collect(CollectKind::Minor);
    Heap::collect(CollectKind::Major);
    check(second, &constant);
    // SAFETY: a live copy.
    unsafe { assert_eq!((*first).number, 8) };
}
