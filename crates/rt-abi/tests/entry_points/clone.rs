//! The copy of `structuredClone`, called as compiled code calls it.

use std::ffi::c_void;
use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::clone_entry::rt_clone_list;
use rt_abi::entry::{rt_alloc_array, rt_array_grow, rt_array_kept, rt_object_is_made, rt_string_from_utf8};
use rt_abi::error::ErrorObject;
use rt_abi::object::kind;
use rt_abi::smp_entry::{Host, receive, rt_core_send, rt_core_take, set_host};
use rt_abi::string_object::bytes;
use rt_abi::value_entry::{rt_value_key, rt_value_size};
use rt_abi::{HELD_UNION, LIST};
use rt_gc::header::{Flags, Header, Region};
use rt_gc::object::header;
use rt_gc::type_info::{HELD_CLOSURE, HELD_POINTER};
use rt_gc::{Arena, CollectKind, Heap, RootHandle, TypeInfo};

const HEAP: u8 = 0;
const ARENA: u8 = 1;
const U8: u32 = 1 << 1;
const F64: u32 = 1 << 8;
/// The arrays of nodes, the nodes and the promises of a program.
const NODES: u32 = 304;
/// Those of bytes.
const BYTES: u32 = 305;
const NODE: u32 = 320;
const PROMISE: u32 = 321;
static TYPES: &[u32] = &[
    4,
    NODES,
    32 | LIST,
    1,
    25,
    2,
    8,
    HELD_POINTER,
    BYTES,
    32 | LIST,
    1,
    25,
    2,
    1,
    U8,
    NODE,
    56,
    4,
    8,
    16,
    32,
    49,
    9,
    0,
    8,
    HELD_POINTER,
    16,
    HELD_POINTER,
    24,
    HELD_CLOSURE,
    40,
    HELD_UNION | F64 | HELD_POINTER,
    PROMISE,
    40,
    2,
    16,
    24,
    0,
];
/// The tags of a union of a number and a pointer.
const NUMBER: u64 = 0;
const POINTER: u64 = 1;

/// `{ name: string, next: Node | null, run?: () => void, value: number | string }`.
#[repr(C)]
struct Node {
    header: Header,
    name: *mut u8,
    next: *mut u8,
    run: [usize; 2],
    tag: u64,
    value: u64,
}

fn start() -> Core {
    let core = Core::start();
    TypeInfo::register_table(TYPES);
    core
}

fn string(text: &str, region: u8) -> *mut u8 {
    // SAFETY: a text of that length.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), region) }
}

/// A node, which nothing keeps alive.
fn node(name: *mut u8, next: *mut u8, region: Region) -> NonNull<Node> {
    let size = size_of::<Node>();
    let made = if region == Region::Arena { Arena::alloc(NODE, size) } else { Heap::alloc(NODE, size) };
    let node = made.cast::<Node>();
    // SAFETY: a new object of that size, which is young.
    unsafe {
        (*node.as_ptr()).name = name;
        (*node.as_ptr()).next = next;
    }
    node
}

fn address(object: NonNull<Node>) -> *mut u8 {
    object.cast::<u8>().as_ptr()
}

/// An array with one object, and a root that keeps it when it is of the heap.
fn list(object: *mut u8, region: u8) -> (*mut u8, Option<RootHandle>) {
    // SAFETY: a type of the program; the array has room for the object.
    unsafe {
        let list = rt_alloc_array(NODES, kind::POINTER, 8, 1, region);
        assert_eq!(rt_object_is_made(list), 1);
        let array = NonNull::new(list).expect("an array").cast::<Array>().as_mut();
        array.elements.cast::<c_void>().cast::<*mut u8>().write(object);
        array.length = 1;
        (list, (region == HEAP).then(|| Heap::root(array_object(list))))
    }
}

fn array_object(array: *mut u8) -> NonNull<u8> {
    NonNull::new(array).expect("an array")
}

/// The first element of an array of nodes.
fn first<'a>(array: *mut u8) -> &'a Node {
    // SAFETY: a live array with a node, which a root keeps.
    unsafe { &**array_object(array).cast::<Array>().as_ref().elements.cast::<c_void>().cast::<*const Node>() }
}

fn next(node: &Node) -> &Node {
    // SAFETY: a live node that has another.
    unsafe { &*node.next.cast::<c_void>().cast::<Node>() }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8_lossy(unsafe { bytes(array_object(string)) }).into_owned()
}

/// The copy of an array, its root and the number of copies of objects with fields.
fn cloned(array: *mut u8) -> (*mut u8, RootHandle, i64) {
    // SAFETY: two live arrays, which roots keep.
    unsafe {
        let made = rt_alloc_array(NODES, kind::POINTER, 8, 0, HEAP);
        let _made = Heap::root(array_object(made));
        let copy = rt_clone_list(made, array);
        (copy, Heap::root(array_object(copy)), array_object(made).cast::<Array>().as_ref().length)
    }
}

/// The code and the message of the error of copying `object`.
fn refused(object: *mut u8) -> (String, String) {
    let (array, _root) = list(object, HEAP);
    // SAFETY: two live arrays.
    let error = unsafe {
        let made = rt_alloc_array(NODES, kind::POINTER, 8, 0, HEAP);
        let _made = Heap::root(array_object(made));
        caught(|| _ = rt_clone_list(made, array)).expect("an error")
    };
    // SAFETY: an error of the runtime.
    let error = unsafe { error.cast::<ErrorObject>().as_ref() };
    (text(error.code), text(error.message))
}

#[test]
fn what_an_arena_has_is_copied_to_the_heap() {
    let _core = start();
    let (copy, _root) = {
        let _arena = Arena::enter();
        let last = node(string("last", ARENA), std::ptr::null_mut(), Region::Arena);
        let one = node(string("one", ARENA), address(last), Region::Arena);
        // SAFETY: two live nodes; the first one follows the second one.
        unsafe {
            (*last.as_ptr()).next = address(one);
            (*last.as_ptr()).tag = POINTER;
            (*last.as_ptr()).value = string("held", ARENA).expose_provenance() as u64;
        }
        let (array, _) = list(address(one), ARENA);
        let (copy, root, count) = cloned(array);
        assert_eq!(count, 2);
        (copy, root)
    };
    Heap::collect(CollectKind::Major);
    let one = first(copy);
    let last = next(one);
    assert_eq!((text(one.name), text(last.name)), ("one".to_owned(), "last".to_owned()));
    let held = usize::try_from(last.value).expect("an address");
    assert_eq!((last.tag, text(std::ptr::with_exposed_provenance_mut(held))), (POINTER, "held".to_owned()));
    assert!(std::ptr::eq(next(last), one), "a cycle stays a cycle");
    for object in [copy, one.name, one.next, last.name] {
        // SAFETY: live objects.
        assert_eq!(unsafe { header(array_object(object)) }.region(), Region::Heap);
    }
}

#[test]
fn a_text_of_the_heap_is_shared_and_a_number_like_an_address_is_no_pointer() {
    let _core = start();
    let name = string("name", HEAP);
    let _name = Heap::root(array_object(name));
    let one = node(name, std::ptr::null_mut(), Region::Heap);
    // SAFETY: a live node.
    unsafe {
        (*one.as_ptr()).tag = NUMBER;
        (*one.as_ptr()).value = name.expose_provenance() as u64;
    }
    let (array, _root) = list(address(one), HEAP);
    let (copy, _copy, _) = cloned(array);
    let made = first(copy);
    assert!(!std::ptr::eq(made, one.as_ptr()));
    assert_eq!((made.name, made.next.is_null()), (name, true));
    assert_eq!((made.tag, made.value), (NUMBER, name.expose_provenance() as u64));
}

#[test]
fn a_long_list_needs_no_stack() {
    const COUNT: i64 = if cfg!(miri) { 50 } else { 100_000 };
    let _core = start();
    let mut head = node(string("0", HEAP), std::ptr::null_mut(), Region::Heap);
    let mut kept = Heap::root(head.cast());
    for _ in 1..COUNT {
        let name = string("n", HEAP);
        let _name = Heap::root(array_object(name));
        head = node(name, address(head), Region::Heap);
        kept = Heap::root(head.cast());
    }
    let (array, _root) = list(address(head), HEAP);
    drop(kept);
    assert_eq!(cloned(array).2, COUNT);
}

#[test]
fn a_function_a_promise_a_symbol_and_a_weak_reference_have_no_copy() {
    let _core = start();
    let one = node(string("one", HEAP), std::ptr::null_mut(), Region::Heap);
    let _one = Heap::root(one.cast());
    // SAFETY: a live node.
    unsafe { (*one.as_ptr()).run = [16, 0] };
    let says = |what: &str| ("ERR_NOT_CLONEABLE".to_owned(), format!("structuredClone cannot copy {what}"));
    assert_eq!(refused(address(one)), says("a function"));
    assert_eq!(refused(Heap::alloc(PROMISE, 40).as_ptr()), says("a promise or a generator"));
    assert_eq!(refused(Heap::alloc(kind::SYMBOL, 16).as_ptr()), says("a symbol"));
    // SAFETY: a live key, and no value.
    let cell = unsafe { Heap::weak_cell(one.cast(), std::ptr::null_mut(), std::ptr::null_mut()) };
    assert_eq!(refused(cell.expect("a cell").as_ptr()), says("a weak reference"));
}

/// The key of a list with `object`.
fn key(object: *mut u8) -> String {
    let (array, _root) = list(object, HEAP);
    // SAFETY: a live array.
    text(unsafe { rt_value_key(array) })
}

/// A node of the heap with a number and the node that follows it, which a root keeps.
fn numbered(name: &str, value: u64, next: *mut u8) -> (*mut u8, RootHandle) {
    let _next = NonNull::new(next).map(Heap::root);
    let name = string(name, HEAP);
    let _name = Heap::root(array_object(name));
    let made = node(name, next, Region::Heap);
    // SAFETY: a live node.
    unsafe { (*made.as_ptr()).value = value };
    (address(made), Heap::root(made.cast()))
}

#[test]
fn two_values_have_the_same_key_only_when_they_are_equal() {
    let _core = start();
    let (one, _one) = numbered("a", 1, std::ptr::null_mut());
    let (same, _same) = numbered("a", 1, std::ptr::null_mut());
    assert_eq!(key(one), key(same));
    let (number, _number) = numbered("a", 2, std::ptr::null_mut());
    let (name, _name) = numbered("b", 1, std::ptr::null_mut());
    let (longer, _longer) = numbered("a", 1, one);
    let (deeper, _deeper) = numbered("a", 1, name);
    let keys: std::collections::BTreeSet<String> = [one, number, name, longer, deeper].map(key).into();
    assert_eq!(keys.len(), 5);
}

#[test]
fn the_size_of_a_value_has_all_that_it_reaches() {
    let _core = start();
    let size = |object| {
        let (array, _root) = list(object, HEAP);
        // SAFETY: a live array.
        unsafe { rt_value_size(array) }
    };
    let (short, _short) = numbered("a", 1, std::ptr::null_mut());
    let (long, _long) = numbered(&"a".repeat(1000), 1, std::ptr::null_mut());
    let (both, _both) = numbered("a", 1, long);
    assert_eq!(size(long) - size(short), 999);
    assert!(size(both) > size(long) + i64::try_from(size_of::<Node>()).expect("a size"));
}

#[test]
fn a_promise_is_no_part_of_a_key() {
    let _core = start();
    let promise = Heap::alloc(PROMISE, 40);
    let (array, _root) = list(promise.as_ptr(), HEAP);
    // SAFETY: a live array.
    let error = unsafe { caught(|| _ = rt_value_key(array)).expect("an error").cast::<ErrorObject>().as_ref() };
    assert_eq!(text(error.code), "ERR_NOT_SENDABLE");
    // SAFETY: a live array.
    assert_eq!(unsafe { rt_value_size(array) }, 0);
}

/// An array of four bytes that are of a key.
fn secret(region: u8) -> *mut u8 {
    // SAFETY: a type of the program; the array has room for the bytes.
    unsafe {
        let made = rt_alloc_array(BYTES, kind::RAW, 1, 4, region);
        let array = array_object(made).cast::<Array>().as_mut();
        array.elements.write_bytes(7, 4);
        array.length = 4;
        Heap::mark_secret(array.buffer().expect("the bytes").cast());
        made
    }
}

/// Whether the bytes of `array`, one of the heap, are erased when they are freed.
fn is_erased_later(array: *mut u8) -> bool {
    // SAFETY: a live array with bytes.
    unsafe { header(array_object(array).cast::<Array>().as_ref().buffer().expect("the bytes").cast()) }
        .has(Flags::SECRET)
}

#[test]
fn the_bytes_of_a_key_are_erased_wherever_they_are_copied() {
    let _core = start();
    let first = secret(HEAP);
    let _first = Heap::root(array_object(first));
    let (made, _made) = list(first, HEAP);
    // SAFETY: live arrays, which the roots keep; nothing collects after the last one.
    unsafe {
        array_object(made).cast::<Array>().as_mut().length = 0;
        let copy = rt_clone_list(made, first);
        assert!(copy != first && is_erased_later(copy), "a copy");
        rt_array_grow(first, kind::RAW, 1, 64);
        assert!(is_erased_later(first), "with more room");
        let _arena = Arena::enter();
        assert!(is_erased_later(rt_array_kept(secret(ARENA))), "out of the arena");
        let plain = rt_alloc_array(BYTES, kind::RAW, 1, 4, HEAP);
        rt_array_grow(plain, kind::RAW, 1, 64);
        assert!(!is_erased_later(plain), "what is no key");
    }
}

#[test]
fn the_bytes_of_a_key_are_erased_in_another_core() {
    let _core = start();
    set_host(Host { id: || 0, count: || 1, send: |_, parcel| receive(parcel, || panic!("nothing waits")) });
    let sent = secret(HEAP);
    let _sent = Heap::root(array_object(sent));
    let (made, _made) = list(sent, HEAP);
    // SAFETY: as above.
    unsafe {
        array_object(made).cast::<Array>().as_mut().length = 0;
        rt_core_send(sent, 0);
        assert!(is_erased_later(rt_core_take(made)));
    }
}
