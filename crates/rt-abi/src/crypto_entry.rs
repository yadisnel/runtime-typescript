//! The functions of `rt:crypto`, which `rt-std-crypto` computes. The answer of each one goes to an array of `u8`
//! of the program: a byte with the number of the error, 0 for none, and then the bytes of the result or the text of the
//! error.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_gc::object::kind;
use rt_gc::{Heap, OutOfMemory};
use rt_std_crypto::call::{Arguments, Operation, hash_algorithm, run};
use rt_std_crypto::hash::Hasher;
use rt_std_crypto::random::{Call, Pool};
use rt_std_crypto::{Error, Secret};
use rt_std_encoding::hex;

use crate::array::Array;
use crate::bytes::{bytes_of, fill};
use crate::entry::{DONE, EntryPoint, named, object, or_throw, thrown};
use crate::fail::memory_error;
use crate::jobs::{self, Ending, Work};
use crate::unwind::throwing;

/// The first byte of an answer without an error.
const FINE: u8 = 0;
/// The object of a hash in progress: its header and its number.
const HASHER_SIZE: usize = 16;

/// What gives the random bytes of the process when it is not the system.
static CALL: OnceLock<Call> = OnceLock::new();

/// Sets what gives the random bytes, before the first ones are asked for: the worker of a build has none, and ends
/// there.
///
/// # Panics
///
/// When it is set already.
pub fn set_random_call(call: Call) {
    assert!(CALL.set(call).is_ok(), "the random bytes of the process are set twice");
}

fn pool() -> Pool {
    CALL.get().map_or_else(Pool::new, |call| Pool::from_call(*call))
}

/// `length` random bytes of the core in base64url; nothing when the system gives none.
pub(crate) fn token(length: usize) -> Option<String> {
    RANDOM.with_borrow_mut(|random| random.token(length)).ok()
}

/// `N` random bytes of the core in hexadecimal; nothing when the system gives none.
pub(crate) fn random_hex<const N: usize>() -> Option<String> {
    let mut bytes = [0; N];
    RANDOM.with_borrow_mut(|random| random.fill(&mut bytes)).ok()?;
    String::from_utf8(hex::encode(&bytes, false)).ok()
}

thread_local! {
    /// The random bytes of the core.
    static RANDOM: RefCell<Pool> = RefCell::new(pool());
    /// The hashes in progress of the core, by their number.
    static HASHERS: RefCell<BTreeMap<u64, Hasher>> = const { RefCell::new(BTreeMap::new()) };
    static LAST_HASHER: Cell<u64> = const { Cell::new(0) };
}

/// The elements of an array.
///
/// # Safety
///
/// `array` is a live array of `T` that stays as it is during `'a`.
unsafe fn elements<'a, T>(array: *mut u8) -> &'a [T] {
    // SAFETY: the caller's contract; an array without elements may have no buffer.
    unsafe {
        let array = object(array).cast::<Array>().as_ref();
        let first = NonNull::new(array.elements).map_or(NonNull::dangling(), NonNull::cast::<T>);
        std::slice::from_raw_parts(first.as_ptr(), usize::try_from(array.length).unwrap_or(0))
    }
}

/// Marks the bytes of `array`, which have a secret: their memory is erased when it is freed.
///
/// # Safety
///
/// `array` is a live array.
unsafe fn keep_secret(array: NonNull<u8>) {
    // SAFETY: the caller's contract; the buffer of a live array is alive.
    unsafe {
        if let Some(buffer) = array.cast::<Array>().as_ref().buffer() {
            Heap::mark_secret(buffer.cast());
        }
    }
}

/// What the program gave to an operation.
struct Given<'a> {
    parts: Vec<&'a [u8]>,
    numbers: &'a [i64],
}

impl<'a> Given<'a> {
    /// `places` has the start and the end of each of the `arrays`, and then the numbers. The secret of `operation` is
    /// marked.
    ///
    /// # Safety
    ///
    /// `arrays` is a live array of arrays of `u8`, and `places` one of `i64` with two places inside each of them. They
    /// stay as they are during `'a`.
    unsafe fn read(operation: Operation, arrays: *mut u8, places: *mut u8) -> Self {
        // SAFETY: the caller's contract.
        let (arrays, places) = unsafe { (elements::<NonNull<u8>>(arrays), elements::<i64>(places)) };
        let (ends, numbers) = places.split_at(arrays.len() * 2);
        if let Some(secret) = operation.secret_part().and_then(|at| arrays.get(at)) {
            // SAFETY: the caller's contract.
            unsafe { keep_secret(*secret) };
        }
        let part = |(array, ends): (&NonNull<u8>, &[i64; 2])| {
            // SAFETY: the caller's contract.
            let bytes: &'a [u8] = unsafe { bytes_of(*array) };
            &bytes[place(ends[0])..place(ends[1])]
        };
        Self { parts: arrays.iter().zip(ends.as_chunks::<2>().0).map(part).collect(), numbers }
    }
}

/// A place in an array of the program.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

/// Puts the answer of `operation` in `out`.
///
/// # Safety
///
/// `out` is a live array of `u8`, which the caller keeps alive.
unsafe fn answer(operation: Operation, result: Result<Secret, Error>, out: NonNull<u8>) -> Result<(), OutOfMemory> {
    // SAFETY: the caller's contract.
    unsafe {
        match result {
            Ok(bytes) => {
                fill(out, &[&[FINE], &bytes])?;
                if operation.gives_secret() {
                    keep_secret(out);
                }
                Ok(())
            }
            Err(error) => fill(out, &[&[error.number()], error.to_string().as_bytes()]),
        }
    }
}

/// The operation with a number that `std/crypto` wrote.
fn operation_of(number: i32) -> Operation {
    let known = usize::try_from(number).ok().and_then(|at| Operation::ALL.get(at));
    *known.expect("rt: an operation of rt:crypto that does not exist")
}

/// The memory of the core, in KiB.
fn memory_kib() -> u32 {
    u32::try_from(Heap::limit() >> 10).unwrap_or(u32::MAX)
}

fn done(result: Result<(), OutOfMemory>) -> usize {
    match result {
        Ok(()) => DONE,
        Err(failure) => thrown(memory_error(failure)).addr(),
    }
}

unsafe extern "C" fn crypto_run(operation: i32, arrays: *mut u8, places: *mut u8, out: *mut u8) -> usize {
    let operation = operation_of(operation);
    // SAFETY: the contract of `rt_crypto_run`. The result is made before `out`, which is none of the arrays, changes.
    let result = unsafe {
        let given = Given::read(operation, arrays, places);
        let arguments = Arguments { parts: &given.parts, numbers: given.numbers, memory_kib: memory_kib() };
        RANDOM.with_borrow_mut(|random| run(operation, &arguments, random))
    };
    // SAFETY: the contract of `rt_crypto_run`.
    done(unsafe { answer(operation, result, object(out)) })
}

throwing! {
    /// Runs an operation of `rt:crypto` and puts its answer in `out`.
    fn rt_crypto_run(operation: i32, arrays: *mut u8, places: *mut u8, out: *mut u8) -> () = crypto_run;
}

/// Runs an operation on another thread and puts its answer in `out`; then it settles `promise`.
///
/// # Safety
///
/// As for `rt_crypto_run`. `promise` is a pending promise of the heap without a value, and `out` is in the heap.
///
/// # Panics
///
/// In a process that did not start the runtime. It ends the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_crypto_start(
    promise: *mut u8,
    operation: i32,
    arrays: *mut u8,
    places: *mut u8,
    out: *mut u8,
) {
    let operation = operation_of(operation);
    // SAFETY: the contract of this function. The other thread gets copies, which are erased when it ends.
    let (parts, numbers) = unsafe {
        let given = Given::read(operation, arrays, places);
        let parts: Vec<Secret> = given.parts.iter().map(|part| part.to_vec().into()).collect();
        (parts, given.numbers.to_vec())
    };
    let memory_kib = memory_kib();
    let work: Work = Box::new(move || {
        let parts: Vec<&[u8]> = parts.iter().map(|part| &**part).collect();
        let result = run(operation, &Arguments { parts: &parts, numbers: &numbers, memory_kib }, &mut pool());
        let ending: Ending = Box::new(move |out| {
            // SAFETY: the table of the work keeps `out`.
            unsafe { answer(operation, result, out) }.map_err(memory_error)
        });
        ending
    });
    // SAFETY: the contract of this function.
    unsafe { jobs::start(promise, out, work) };
}

/// The number of the hash in progress `hasher`.
///
/// # Safety
///
/// `hasher` came from `rt_crypto_hasher_new`.
unsafe fn number_of(hasher: NonNull<u8>) -> NonNull<u64> {
    // SAFETY: the caller's contract; the number follows the header.
    unsafe { hasher.cast::<u64>().add(1) }
}

/// Forgets the hash of a dead object.
fn forget(hasher: NonNull<u8>) {
    // SAFETY: the finalizer of an object that `hasher_new` made, which is still readable.
    let number = unsafe { number_of(hasher).read() };
    HASHERS.with_borrow_mut(|all| all.remove(&number));
}

extern "C" fn hasher_new(algorithm: i32) -> *mut u8 {
    let algorithm = hash_algorithm(algorithm.into()).expect("rt: a hash of rt:crypto that does not exist");
    let made = Heap::try_alloc(kind::RAW, HASHER_SIZE).inspect(|hasher| {
        let number = LAST_HASHER.get() + 1;
        LAST_HASHER.set(number);
        // SAFETY: a new object with room for its number.
        unsafe { number_of(*hasher).write(number) };
        HASHERS.with_borrow_mut(|all| all.insert(number, Hasher::new(algorithm)));
        Heap::register_finalizer(*hasher, forget);
    });
    or_throw(made, memory_error)
}

throwing! {
    /// A new hash in progress, which has no data.
    fn rt_crypto_hasher_new(algorithm: i32) -> *mut u8 = hasher_new;
}

/// Calls `f` with the state of `hasher`.
///
/// # Safety
///
/// As in [`number_of`], and `hasher` is alive.
unsafe fn with_hasher<R>(hasher: *mut u8, f: impl FnOnce(&mut Hasher) -> R) -> R {
    // SAFETY: the caller's contract.
    let number = unsafe { number_of(object(hasher)).read() };
    HASHERS.with_borrow_mut(|all| f(all.get_mut(&number).expect("the state of a live hash")))
}

/// Adds the bytes from `start` to `end` to a hash in progress.
///
/// # Safety
///
/// `hasher` is a live hash in progress, and `bytes` a live array of `u8` with those places.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_crypto_hasher_update(hasher: *mut u8, bytes: *mut u8, start: i64, end: i64) {
    // SAFETY: the contract of this function.
    unsafe {
        let data = &bytes_of(object(bytes))[place(start)..place(end)];
        with_hasher(hasher, |state| state.update(data));
    }
}

unsafe extern "C" fn hasher_digest(hasher: *mut u8, out: *mut u8) -> usize {
    // SAFETY: the contract of `rt_crypto_hasher_digest`.
    unsafe {
        let digest = with_hasher(hasher, |state| state.digest());
        done(fill(object(out), &[&[FINE], &digest]))
    }
}

throwing! {
    /// Puts in `out` the hash of the data so far, as `rt_crypto_run` puts its answers.
    fn rt_crypto_hasher_digest(hasher: *mut u8, out: *mut u8) -> () = hasher_digest;
}

/// The functions of this module.
pub(crate) fn crypto_entry_points() -> [EntryPoint; 5] {
    named![rt_crypto_hasher_digest, rt_crypto_hasher_new, rt_crypto_hasher_update, rt_crypto_run, rt_crypto_start]
}
