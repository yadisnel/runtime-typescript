//! The entry points of `rt:crypto` (046): the answers, the secrets that are erased, the hashes in progress and the slow
//! work of another thread.

use std::cell::{Cell, RefCell};
use std::pin::pin;
use std::ptr::NonNull;
use std::sync::Once;
use std::task::{Context, Poll, Waker};

use rt_abi::array::Array;
use rt_abi::crypto_entry::{
    rt_crypto_hasher_digest, rt_crypto_hasher_new, rt_crypto_hasher_update, rt_crypto_run, rt_crypto_start,
};
use rt_abi::entry::{rt_alloc_array, rt_await, rt_promise_new};
use rt_abi::header::{Flags, Region};
use rt_abi::jobs::{self, Host, Idle, Work};
use rt_abi::microtasks;
use rt_abi::object::{header, kind};
use rt_abi::promise::{Promise, PromiseState};
use rt_gc::{CollectKind, Heap, TypeInfo};
use rt_std_crypto::call::Operation;

use crate::common::Core;

const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 311;
const FINE: u8 = 0;
const KEY_ERROR: u8 = 2;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

/// An array of the elements `data`, of the type `element`.
fn array<T: Copy>(data: &[T], element: u32) -> *mut u8 {
    let (length, size) = (i64::try_from(data.len()).expect("a length"), u32::try_from(size_of::<T>()).expect("a size"));
    // SAFETY: a type of the runtime, and a new array with room for the data.
    unsafe {
        let made = rt_alloc_array(kind::ARRAY, element, size, length, HEAP);
        let array = live(made).cast::<Array>().as_ptr();
        if !data.is_empty() {
            (*array)
                .elements
                .cast::<std::ffi::c_void>()
                .cast::<T>()
                .copy_from_nonoverlapping(data.as_ptr(), data.len());
        }
        (*array).length = length;
        made
    }
}

fn bytes(data: &[u8]) -> *mut u8 {
    array(data, kind::RAW)
}

fn read(bytes: *mut u8) -> Vec<u8> {
    // SAFETY: a live array of bytes.
    unsafe { rt_abi::bytes::bytes_of(live(bytes)) }.to_vec()
}

fn number(operation: Operation) -> i32 {
    let at = Operation::ALL.iter().position(|other| *other == operation).expect("an operation");
    i32::try_from(at).expect("few operations")
}

/// The arrays and the places of an operation over the whole of each of the `parts`.
fn given(parts: &[*mut u8], numbers: &[i64]) -> (*mut u8, *mut u8) {
    let ends = parts.iter().flat_map(|part| [0, i64::try_from(read(*part).len()).expect("a length")]);
    let places: Vec<i64> = ends.chain(numbers.iter().copied()).collect();
    (array(parts, kind::POINTER), array(&places, kind::RAW))
}

/// The number of the error of an operation, and the rest of its answer.
fn run(operation: Operation, parts: &[*mut u8], numbers: &[i64]) -> (u8, Vec<u8>, *mut u8) {
    let ((arrays, places), out) = (given(parts, numbers), bytes(b""));
    // SAFETY: live arrays of the types that the function takes.
    unsafe { rt_crypto_run(number(operation), arrays, places, out) };
    let answer = read(out);
    (answer[0], answer[1..].to_vec(), out)
}

/// Whether the buffer of an array has the mark of a secret.
fn is_secret(bytes: *mut u8) -> bool {
    // SAFETY: a live array and its buffer.
    unsafe {
        let buffer = live(bytes).cast::<Array>().as_ref().buffer().expect("a buffer");
        header(buffer.cast()).has(Flags::SECRET)
    }
}

#[test]
fn an_answer_has_its_error_before_its_bytes() {
    let _core = Core::start();
    let (key, text) = (bytes(&[7; 32]), bytes(b"text"));
    let (failure, token, _) = run(Operation::AeadSeal, &[key, text, bytes(b"")], &[]);
    assert_eq!((failure, token.starts_with(b"v1.")), (FINE, true));
    assert_eq!(run(Operation::AeadOpen, &[key, bytes(&token), bytes(b"")], &[]).1, b"text");
    let (failure, message, _) = run(Operation::AeadSeal, &[text, text, bytes(b"")], &[]);
    assert_eq!((failure, message.as_slice()), (KEY_ERROR, &b"an AES-128 key has 16 bytes and the others 32"[..]));
}

#[test]
fn an_operation_reads_the_places_it_is_given() {
    let _core = Core::start();
    let (data, out) = (bytes(b"..abc.."), bytes(b"what it had before, longer than the answer that comes"));
    let (arrays, places) = (array(&[data], kind::POINTER), array(&[2_i64, 5, 0], kind::RAW));
    // SAFETY: live arrays of the types that the function takes.
    unsafe { rt_crypto_run(number(Operation::Hash), arrays, places, out) };
    let whole = run(Operation::Hash, &[bytes(b"abc")], &[0]).1;
    assert_eq!(read(out)[1..], whole);
}

#[test]
fn keys_are_marked_and_nothing_else_is() {
    let _core = Core::start();
    let (key, data) = (bytes(b"key"), bytes(b"data"));
    let (_, _, mac) = run(Operation::HmacSign, &[key, data], &[0]);
    assert_eq!((is_secret(key), is_secret(data), is_secret(mac)), (true, false, false));
    let (_, _, derived) = run(Operation::Hkdf, &[key, data, data], &[0, 32]);
    assert!(is_secret(derived));
    let (failure, _, message) = run(Operation::Hkdf, &[key, data, data], &[0, 0]);
    assert_eq!((failure, is_secret(message)), (3, false));
}

#[test]
fn a_hash_in_progress_dies_with_its_object() {
    let _core = Core::start();
    let hasher = rt_hasher(0);
    let kept = Heap::root(live(hasher));
    let digest = || {
        let out = bytes(b"");
        // SAFETY: a live hash and a live array.
        unsafe { rt_crypto_hasher_digest(hasher, out) };
        read(out)[1..].to_vec()
    };
    for part in [&b"hello "[..], b"world"] {
        let data = bytes(part);
        // SAFETY: as before.
        unsafe { rt_crypto_hasher_update(hasher, data, 0, i64::try_from(part.len()).expect("a length")) };
    }
    let whole = run(Operation::Hash, &[bytes(b"hello world")], &[0]).1;
    Heap::collect(CollectKind::Major);
    assert_eq!((digest(), digest()), (whole.clone(), whole));
    drop(kept);
    Heap::collect(CollectKind::Major);
    Heap::collect(CollectKind::Major);
    // Another one starts without data.
    let other = Heap::root(live(rt_hasher(0)));
    let out = bytes(b"");
    // SAFETY: as before.
    unsafe { rt_crypto_hasher_digest(other.object().as_ptr(), out) };
    assert_eq!(read(out)[1..], run(Operation::Hash, &[bytes(b"")], &[0]).1);
}

fn rt_hasher(algorithm: i32) -> *mut u8 {
    // SAFETY: a hash that exists.
    unsafe { rt_crypto_hasher_new(algorithm) }
}

thread_local! {
    static WORK: RefCell<Vec<(i64, Work)>> = const { RefCell::new(Vec::new()) };
    static ENDED: Cell<usize> = const { Cell::new(0) };
}

extern "C-unwind" fn ended(_: *mut u8) {
    ENDED.set(ENDED.get() + 1);
}

/// Starts the key of a password; gives its promise and where its answer goes, which only the table of the work keeps.
fn derive() -> (*mut u8, *mut u8) {
    let (arrays, places) = given(&[bytes(b"password"), bytes(b"salt")], &[0, 1, 32]);
    let _parts = (Heap::root(live(arrays)), Heap::root(live(places)));
    let out = bytes(b"");
    let _out = Heap::root(live(out));
    // SAFETY: a promise without a value, live arrays, and an array of the heap.
    unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        let _root = Heap::root(live(promise));
        rt_await(promise, promise, ended);
        rt_crypto_start(promise, number(Operation::Pbkdf2), arrays, places, out);
        (promise, out)
    }
}

fn state(promise: *mut u8) -> PromiseState {
    // SAFETY: a live promise.
    unsafe { live(promise).cast::<Promise>().as_ref() }.state
}

/// Ends each work that waits: on another thread, or without running it, for a reason.
fn end_work(why: Option<&str>) {
    for (id, work) in WORK.with_borrow_mut(std::mem::take) {
        let outcome =
            why.map_or_else(|| std::thread::spawn(work).join().map_err(|_| String::new()), |why| Err(why.into()));
        jobs::end(id, outcome, || {
            microtasks::run();
        });
    }
}

#[test]
fn slow_work_runs_on_another_thread() {
    static HOST: Once = Once::new();
    HOST.call_once(|| jobs::set_host(Host { start: |id, work| WORK.with_borrow_mut(|all| all.push((id, work))) }));
    let _core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    let mut context = Context::from_waker(Waker::noop());
    let mut idle = pin!(Idle);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()));
    let (promise, out) = derive();
    // SAFETY: a live array.
    assert_eq!(unsafe { header(live(out)) }.region(), Region::Heap);
    Heap::collect(CollectKind::Major);
    assert_eq!((state(promise), idle.as_mut().poll(&mut context)), (PromiseState::Pending, Poll::Pending));
    let _kept = (Heap::root(live(promise)), Heap::root(live(out)));
    end_work(None);
    assert_eq!((state(promise), ENDED.get(), jobs::is_idle()), (PromiseState::Fulfilled, 1, true));
    assert_eq!(read(out)[1..], run(Operation::Pbkdf2, &[bytes(b"password"), bytes(b"salt")], &[0, 1, 32]).1);
    assert!(is_secret(out));
    let (refused, out) = derive();
    let _kept = (Heap::root(live(refused)), Heap::root(live(out)));
    end_work(Some("the core's queue of blocking calls is full"));
    assert_eq!((state(refused), ENDED.get(), read(out)), (PromiseState::Rejected, 2, Vec::new()));
    jobs::end(1, Err(String::new()), || panic!("this work ended before"));
}
