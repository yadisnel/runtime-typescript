//! The functions that give a promise: those of the pool and those that are `async`. The runtime has a job as a pointer
//! and a table of functions, so it shares no type of Rust with the crate, which another compiler may have built.
#![expect(unsafe_code)]

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::ptr;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use super::thrown::{Thrown, caught};

/// What wakes a job, given by the runtime. It has a use of `data` until `drop`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Waking {
    /// What the functions take.
    pub data: *const c_void,
    /// Adds a use of it.
    pub clone: unsafe extern "C" fn(*const c_void),
    /// Asks for another poll, from any thread. The use stays.
    pub wake: unsafe extern "C" fn(*const c_void),
    /// Takes a use of it away.
    pub drop: unsafe extern "C" fn(*const c_void),
}

/// What a job left. The pointers are good until the job is dropped.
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

/// What the runtime does with a job.
#[repr(C)]
#[derive(Debug)]
pub struct Table {
    /// Runs the work of a blocking function, on a thread of the pool; null for an `async` one.
    pub run: Option<unsafe extern "C" fn(*mut c_void)>,
    /// Goes on with an `async` function, on its core, and says whether it ended; null for a blocking one.
    pub poll: Option<unsafe extern "C" fn(*mut c_void, *const Waking) -> u8>,
    /// Says what it left, once it ended.
    pub outcome: unsafe extern "C" fn(*const c_void, *mut Outcome),
    /// Frees it.
    pub drop: unsafe extern "C" fn(*mut c_void),
}

unsafe extern "C-unwind" {
    /// Takes a job, and gives its number.
    fn rt_ffi_start(job: *mut c_void, table: *const Table) -> i64;
}

/// A job that the runtime has not taken yet.
#[derive(Debug)]
pub struct Job {
    data: *mut c_void,
    table: &'static Table,
}

/// The work of a job and, once it ended, what it left.
struct Work<W> {
    work: Option<W>,
    left: Result<Vec<u8>, Thrown>,
}

impl<W> Work<W> {
    fn job(work: W, table: &'static Table) -> Job {
        let work = Self { work: Some(work), left: Ok(Vec::new()) };
        Job { data: Box::into_raw(Box::new(work)).cast(), table }
    }
}

/// The table of a blocking function.
struct Blocking<W>(W);

impl<W: FnOnce() -> Result<Vec<u8>, Thrown> + Send + 'static> Blocking<W> {
    const TABLE: Table = Table { run: Some(run::<W>), poll: None, outcome: outcome::<W>, drop: free::<W> };
}

/// The table of an `async` function.
struct Async<W>(W);

impl<W: Future<Output = Result<Vec<u8>, Thrown>> + 'static> Async<W> {
    const TABLE: Table = Table { run: None, poll: Some(poll::<W>), outcome: outcome::<W>, drop: free::<W> };
}

/// The job of a blocking function.
pub fn blocking<W: FnOnce() -> Result<Vec<u8>, Thrown> + Send + 'static>(work: W) -> Job {
    Work::job(work, &Blocking::<W>::TABLE)
}

/// The job of an `async` function.
pub fn future<W: Future<Output = Result<Vec<u8>, Thrown>> + 'static>(work: W) -> Job {
    Work::job(work, &Async::<W>::TABLE)
}

/// Gives a job to the runtime, and its number to the program.
#[must_use]
pub fn start(Job { data, table }: Job) -> i64 {
    // SAFETY: the job is the runtime's from here on, and its table never dies.
    unsafe { rt_ffi_start(data, ptr::from_ref(table)) }
}

unsafe extern "C" fn run<W: FnOnce() -> Result<Vec<u8>, Thrown>>(data: *mut c_void) {
    // SAFETY: `data` is the job of this table, and only one thread has it at a time.
    let job = unsafe { &mut *data.cast::<Work<W>>() };
    if let Some(work) = job.work.take() {
        job.left = caught(work);
    }
}

unsafe extern "C" fn poll<W: Future<Output = Result<Vec<u8>, Thrown>>>(data: *mut c_void, waking: *const Waking) -> u8 {
    // SAFETY: `data` is the job of this table, which stays on its core, and `waking` is good during the call.
    let (job, waker) = unsafe { (&mut *data.cast::<Work<W>>(), waker(*waking)) };
    let Some(work) = &mut job.work else { return 1 };
    // SAFETY: the job is in a box that nobody moves until it is freed, and a future that ended is dropped in place.
    let work = unsafe { Pin::new_unchecked(work) };
    let polled = catch_unwind(AssertUnwindSafe(|| work.poll(&mut Context::from_waker(&waker))));
    match polled {
        Ok(Poll::Pending) => return 0,
        Ok(Poll::Ready(left)) => job.left = left,
        Err(payload) => job.left = Err(Thrown::of_panic(&*payload)),
    }
    // Assigning drops the future where it is.
    job.work = None;
    1
}

unsafe extern "C" fn outcome<W>(data: *const c_void, out: *mut Outcome) {
    // SAFETY: `data` is the job of this table, which ended, and `out` is of the caller.
    let (job, out) = unsafe { (&*data.cast::<Work<W>>(), &mut *out) };
    *out = match &job.left {
        Ok(bytes) => Outcome { start: bytes.as_ptr(), length: bytes.len(), code: ptr::null(), code_length: 0 },
        Err(Thrown { message, code }) => {
            let (start, length) = (message.as_ptr(), message.len());
            Outcome { start, length, code: code.as_ptr(), code_length: code.len() }
        }
    };
}

unsafe extern "C" fn free<W>(data: *mut c_void) {
    // SAFETY: `data` came from the box of a job of this table, and the runtime frees it once.
    let job = unsafe { Box::from_raw(data.cast::<Work<W>>()) };
    // A panic of a destructor has nobody to tell it to.
    let _ = catch_unwind(AssertUnwindSafe(|| drop(job)));
}

/// The waker of a poll, with a use of its own of what the runtime gave.
unsafe fn waker(waking: Waking) -> Waker {
    // SAFETY: the caller has a use of `data`; the new one is of the waker.
    unsafe {
        (waking.clone)(waking.data);
        Waker::from_raw(raw(waking))
    }
}

fn raw(waking: Waking) -> RawWaker {
    RawWaker::new(Box::into_raw(Box::new(waking)).cast(), &WAKER)
}

const WAKER: RawWakerVTable = RawWakerVTable::new(waker_clone, waker_wake, waker_wake_by_ref, waker_drop);

unsafe fn waker_clone(data: *const ()) -> RawWaker {
    // SAFETY: `data` is the box of `raw`, and the new use is of the new waker.
    unsafe {
        let waking = *data.cast::<Waking>();
        (waking.clone)(waking.data);
        raw(waking)
    }
}

unsafe fn waker_wake(data: *const ()) {
    // SAFETY: the waker ends here.
    unsafe {
        waker_wake_by_ref(data);
        waker_drop(data);
    }
}

unsafe fn waker_wake_by_ref(data: *const ()) {
    // SAFETY: `data` is the box of `raw`, which has a use of what the runtime gave.
    unsafe {
        let waking = &*data.cast::<Waking>();
        (waking.wake)(waking.data);
    }
}

unsafe fn waker_drop(data: *const ()) {
    // SAFETY: the box of `raw` is freed once, with its use.
    unsafe {
        let waking = Box::from_raw(data.cast_mut().cast::<Waking>());
        (waking.drop)(waking.data);
    }
}
