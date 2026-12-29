//! What the shims of the native code of a program call, and what `rt:ffi` asks of the runtime (060
//! `contracts/ffi-calls.md`): the values that a crate gives, its errors, and the jobs that settle a promise.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Waker};
use std::{future, ptr, slice};

use rt_gc::Roots;
use rt_gc::object::kind;

use crate::alloc::{new_array, region};
use crate::bytes::{bytes_of, resize};
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::promise::resolve;
use crate::string_object;
use crate::unwind::throwing;

/// The code of a job that the pool did not run.
const NATIVE: &str = "ERR_NATIVE";

/// The elements of an array of `u8`.
const BYTES: (u32, u32) = (kind::RAW, 1);

/// A task of the core.
pub type Task = Pin<Box<dyn Future<Output = ()>>>;
/// The end of some work of the pool: why it did not run, if it did not.
pub type Ran = Pin<Box<dyn Future<Output = Result<(), String>>>>;

/// What the runtime does for the jobs.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// Runs some work on a thread of the pool.
    pub blocking: fn(Box<dyn FnOnce() + Send>) -> Ran,
    /// Runs a task on this core.
    pub spawn: fn(Task),
    /// Runs the microtasks that a settled promise left.
    pub run_microtasks: fn(),
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Sets the host, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the native jobs is set twice");
}

/// What wakes a job: `Waking` of the crate `rt` of the authors.
#[repr(C)]
#[derive(Debug)]
pub struct Waking {
    data: *const c_void,
    clone: unsafe extern "C" fn(*const c_void),
    wake: unsafe extern "C" fn(*const c_void),
    drop: unsafe extern "C" fn(*const c_void),
}

/// What a job left: `Outcome` of the crate `rt` of the authors.
#[repr(C)]
#[derive(Debug)]
pub struct Outcome {
    /// The bytes of the value, or the message of the error.
    pub start: *const u8,
    /// How many.
    pub length: usize,
    /// The code of the error; null for a value.
    pub code: *const u8,
    /// How many bytes the code has.
    pub code_length: usize,
}

/// What the runtime does with a job: `Table` of the crate `rt` of the authors, which describes each function.
#[repr(C)]
#[derive(Debug)]
pub struct Table {
    /// Runs the work of a blocking function; null for an `async` one.
    pub run: Option<unsafe extern "C" fn(*mut c_void)>,
    /// Goes on with an `async` function, and says whether it ended; null for a blocking one.
    pub poll: Option<unsafe extern "C" fn(*mut c_void, *const Waking) -> u8>,
    /// Says what it left.
    pub outcome: unsafe extern "C" fn(*const c_void, *mut Outcome),
    /// Frees it.
    pub drop: unsafe extern "C" fn(*mut c_void),
}

/// A job of a crate.
#[derive(Clone, Copy)]
struct Native {
    data: *mut c_void,
    table: &'static Table,
}

/// A job, with the promise that waits for it.
struct Job {
    native: Native,
    promise: Option<NonNull<u8>>,
    /// Why the pool did not run it.
    refused: Option<String>,
}

#[derive(Default)]
struct Jobs {
    /// How many there have been.
    given: i64,
    live: BTreeMap<i64, Job>,
    /// Who waits for the last one to end.
    idle: Vec<Waker>,
}

impl Jobs {
    fn is_waited(&self) -> bool {
        self.live.values().any(|job| job.promise.is_some())
    }
}

thread_local! {
    static JOBS: RefCell<Jobs> = RefCell::default();
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    JOBS.with_borrow(|jobs| {
        for promise in jobs.live.values().filter_map(|job| job.promise) {
            // SAFETY: a live promise when the program began to wait, and kept alive since then.
            unsafe { roots.value(promise.as_ptr()) };
        }
    });
}

/// Forgets the jobs of the core. One that runs is not freed: a thread of the pool may still have it.
pub(crate) fn stop() {
    for job in JOBS.take().live.into_values().filter(|job| job.promise.is_none()) {
        // SAFETY: nobody else has a job that nobody waits for.
        unsafe { (job.native.table.drop)(job.native.data) };
    }
}

/// Whether no promise of the core waits for a job.
#[must_use]
pub fn is_idle() -> bool {
    !JOBS.with_borrow(Jobs::is_waited)
}

/// Ready when no promise of the core waits for a job.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        JOBS.with_borrow_mut(|jobs| {
            if !jobs.is_waited() {
                return Poll::Ready(());
            }
            jobs.idle.push(context.waker().clone());
            Poll::Pending
        })
    }
}

/// The part of a value of the crate that some bytes are.
///
/// # Safety
///
/// `start` has `length` bytes that nobody writes while the slice is in use.
unsafe fn part<'a>(start: *const u8, length: usize) -> &'a [u8] {
    // SAFETY: the caller's contract; no bytes may have any address.
    if length == 0 { &[] } else { unsafe { slice::from_raw_parts(start, length) } }
}

/// An array of `u8` with a copy of `bytes`.
fn array_of(bytes: &[u8], to: u8) -> *mut u8 {
    let length = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    let array = new_array(kind::ARRAY, BYTES, length, region(to));
    if let Ok(array) = array {
        // SAFETY: a new array with room for them, which nobody else has.
        unsafe {
            resize(array, length);
            bytes_of(array).copy_from_slice(bytes);
        }
    }
    or_throw(array, memory_error)
}

unsafe extern "C" fn ffi_text(start: *const u8, length: usize, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_ffi_text`.
    or_throw(string_object::from_utf8(unsafe { part(start, length) }, region(to)), string_error)
}

unsafe extern "C" fn ffi_bytes(start: *const u8, length: usize, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_ffi_bytes`.
    array_of(unsafe { part(start, length) }, to)
}

unsafe extern "C" fn ffi_throw(message: *const u8, length: usize, code: *const u8, code_length: usize) -> *mut u8 {
    // SAFETY: the contract of `rt_ffi_throw`.
    let (message, code) = unsafe { (part(message, length), part(code, code_length)) };
    thrown(error(ErrorClass::Error, &String::from_utf8_lossy(code), &String::from_utf8_lossy(message)))
}

throwing! {
    /// A string with a copy of the UTF-8 bytes of a crate.
    fn rt_ffi_text(start: *const u8, length: usize, region: u8) -> *mut u8 = ffi_text;
}

throwing! {
    /// An array of `u8` with a copy of the bytes of a crate.
    fn rt_ffi_bytes(start: *const u8, length: usize, region: u8) -> *mut u8 = ffi_bytes;
}

throwing! {
    /// Throws an `Error` with copies of the message and of the code that a crate gives.
    fn rt_ffi_throw(message: *const u8, length: usize, code: *const u8, code_length: usize) -> ! = ffi_throw;
}

/// Takes a job of a crate, and gives its number. It begins when the program waits for it.
///
/// # Safety
///
/// `data` is a new job of `table`, which never dies.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_ffi_start(data: *mut c_void, table: *const Table) -> i64 {
    // SAFETY: the contract of this function.
    let native = Native { data, table: unsafe { &*table } };
    JOBS.with_borrow_mut(|jobs| {
        jobs.given += 1;
        jobs.live.insert(jobs.given, Job { native, promise: None, refused: None });
        jobs.given
    })
}

unsafe extern "C" fn waker_clone(data: *const c_void) {
    // SAFETY: `data` is the waker of `poll`, and the caller has a use of it.
    unsafe { Arc::increment_strong_count(data.cast::<Waker>()) };
}

unsafe extern "C" fn waker_wake(data: *const c_void) {
    // SAFETY: as in `waker_clone`.
    unsafe { &*data.cast::<Waker>() }.wake_by_ref();
}

unsafe extern "C" fn waker_drop(data: *const c_void) {
    // SAFETY: the caller gives back a use of its own.
    unsafe { Arc::decrement_strong_count(data.cast::<Waker>()) };
}

/// The work of a blocking job, for a thread of the pool.
struct Work {
    data: *mut c_void,
    run: unsafe extern "C" fn(*mut c_void),
}

// SAFETY: the crate checked that the work of the job can go to another thread, and only one has it at a time.
unsafe impl Send for Work {}

impl Work {
    fn run(self) {
        // SAFETY: the job is alive until the program takes what it left, which is after this.
        unsafe { (self.run)(self.data) }
    }
}

/// Goes on with an `async` job.
fn poll(native: Native, step: unsafe extern "C" fn(*mut c_void, *const Waking) -> u8, waker: &Waker) -> Poll<()> {
    let waker = Arc::new(waker.clone());
    let waking = Waking { data: Arc::as_ptr(&waker).cast(), clone: waker_clone, wake: waker_wake, drop: waker_drop };
    // SAFETY: the job is alive and of this core; what wakes it is good during the call, and the job counts its uses.
    if unsafe { step(native.data, &raw const waking) } == 0 { Poll::Pending } else { Poll::Ready(()) }
}

/// Runs a job to its end.
async fn ran(host: Host, native: Native) -> Result<(), String> {
    if let Some(run) = native.table.run {
        let work = Work { data: native.data, run };
        (host.blocking)(Box::new(move || work.run())).await?;
    }
    if let Some(step) = native.table.poll {
        future::poll_fn(|context| poll(native, step, context.waker())).await;
    }
    Ok(())
}

/// Settles the promise of the job `id`, which ended.
fn ended(id: i64, ran: Result<(), String>) {
    let promise = JOBS.with_borrow_mut(|jobs| {
        let job = jobs.live.get_mut(&id)?;
        job.refused = ran.err();
        job.promise.take()
    });
    if let Some(promise) = promise {
        // SAFETY: the table kept the promise alive until now, and it has no value. It is in the heap, as its value.
        let settled = unsafe { resolve(promise, promise.as_ptr()) };
        debug_assert!(settled.is_ok(), "a promise without a value");
    }
}

/// Begins the job `id`, and settles `promise` when it ends.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
///
/// # Panics
///
/// Without a host, as in a process that did not start the runtime. It ends the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_ffi_wait(promise: *mut u8, id: i64) {
    let host = *HOST.get().expect("a host for the native jobs");
    let native = JOBS.with_borrow_mut(|jobs| {
        let job = jobs.live.get_mut(&id).expect("a job that nobody took");
        job.promise = Some(object(promise));
        job.native
    });
    (host.spawn)(Box::pin(async move {
        ended(id, ran(host, native).await);
        (host.run_microtasks)();
        let idle =
            JOBS.with_borrow_mut(|jobs| if jobs.is_waited() { Vec::new() } else { std::mem::take(&mut jobs.idle) });
        idle.into_iter().for_each(Waker::wake);
    }));
}

/// Takes what a job left, and frees it.
unsafe extern "C" fn ffi_finish(id: i64, to: u8) -> *mut u8 {
    let job = JOBS.with_borrow_mut(|jobs| jobs.live.remove(&id)).expect("a job that nobody took");
    let Native { data, table } = job.native;
    let mut left = Outcome { start: ptr::null(), length: 0, code: ptr::null(), code_length: 0 };
    let given = if let Some(why) = job.refused {
        thrown(error(ErrorClass::Error, NATIVE, &why))
    } else {
        // SAFETY: the job ended, and what it left is alive until it is freed below.
        unsafe {
            (table.outcome)(data, &raw mut left);
            if left.code.is_null() {
                ffi_bytes(left.start, left.length, to)
            } else {
                ffi_throw(left.start, left.length, left.code, left.code_length)
            }
        }
    };
    // SAFETY: nobody else has the job, which left the table.
    unsafe { (table.drop)(data) };
    given
}

throwing! {
    /// The bytes that the job `id`, which ended, left; it throws its error.
    fn rt_ffi_finish(id: i64, region: u8) -> *mut u8 = ffi_finish;
}

/// The functions of this module.
pub(crate) fn ffi_entry_points() -> [EntryPoint; 6] {
    named![rt_ffi_bytes, rt_ffi_finish, rt_ffi_start, rt_ffi_text, rt_ffi_throw, rt_ffi_wait]
}
