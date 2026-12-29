//! What the shims of the crates of a program call (060), with jobs that the test runs.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::pin::pin;
use std::ptr::{self, NonNull};
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use rt_abi::bytes::bytes_of;
use rt_abi::entry::{rt_await, rt_promise_new};
use rt_abi::error::ErrorObject;
use rt_abi::ffi_entry::{
    Host, Idle, Outcome, Table, Task, Waking, rt_ffi_bytes, rt_ffi_finish, rt_ffi_start, rt_ffi_text, rt_ffi_wait,
    set_host,
};
use rt_abi::microtasks;
use rt_abi::string_object;
use rt_gc::{CollectKind, Heap, TypeInfo};

use crate::common::Core;
use crate::frames::caught;

/// The region of what the runtime gives.
const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 311;

thread_local! {
    static TASKS: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
    static ENDED: Cell<usize> = const { Cell::new(0) };
    static IS_FULL: Cell<bool> = const { Cell::new(false) };
}

/// A core whose jobs run when the test says.
fn start_jobs() -> Core {
    static HOST: Once = Once::new();
    HOST.call_once(|| {
        set_host(Host {
            blocking: |work| {
                if IS_FULL.get() {
                    return Box::pin(async { Err("the pool is full".to_owned()) });
                }
                Box::pin(async move {
                    work();
                    Ok(())
                })
            },
            spawn: |task| TASKS.with_borrow_mut(|tasks| tasks.push(task)),
            run_microtasks: || {
                microtasks::run();
            },
        });
    });
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

/// Polls every task once.
fn step() {
    let tasks = TASKS.take();
    let mut context = Context::from_waker(Waker::noop());
    for mut task in tasks {
        if task.as_mut().poll(&mut context).is_pending() {
            TASKS.with_borrow_mut(|tasks| tasks.push(task));
        }
    }
}

/// A job that says what it leaves.
struct Job {
    polls: usize,
    text: &'static str,
    code: Option<&'static str>,
}

/// How many jobs the tables have freed.
static FREED: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn run(job: *mut c_void) {
    // SAFETY: the job of `start`.
    unsafe { (*job.cast::<Job>()).polls += 1 };
}

unsafe extern "C" fn poll(job: *mut c_void, _: *const Waking) -> u8 {
    // SAFETY: the job of `start`.
    let job = unsafe { &mut *job.cast::<Job>() };
    job.polls += 1;
    u8::from(job.polls == 3)
}

unsafe extern "C" fn outcome(job: *const c_void, out: *mut Outcome) {
    // SAFETY: the job of `start`, and a place of the caller.
    let (job, out) = unsafe { (&*job.cast::<Job>(), &mut *out) };
    assert_ne!(job.polls, 0, "the job ran");
    out.start = job.text.as_ptr();
    out.length = job.text.len();
    out.code = job.code.map_or(ptr::null(), str::as_ptr);
    out.code_length = job.code.map_or(0, str::len);
}

unsafe extern "C" fn free(job: *mut c_void) {
    FREED.fetch_add(1, Ordering::SeqCst);
    // SAFETY: the job of `start`, freed once.
    drop(unsafe { Box::from_raw(job.cast::<Job>()) });
}

static BLOCKING: Table = Table { run: Some(run), poll: None, outcome, drop: free };
static ASYNC: Table = Table { run: None, poll: Some(poll), outcome, drop: free };

fn start(table: &'static Table, text: &'static str, code: Option<&'static str>) -> i64 {
    let job = Box::into_raw(Box::new(Job { polls: 0, text, code }));
    // SAFETY: a new job of the table.
    unsafe { rt_ffi_start(job.cast(), table) }
}

extern "C-unwind" fn ended(_: *mut u8) {
    ENDED.set(ENDED.get() + 1);
}

/// Waits for a job with a promise that the table alone keeps.
fn wait(id: i64) {
    // SAFETY: a promise without a value, which waits for itself; nothing collects before the table has it.
    unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        let _root = Heap::root(NonNull::new(promise).expect("a promise"));
        rt_await(promise, promise, ended);
        rt_ffi_wait(promise, id);
    }
}

fn finished(id: i64) -> Vec<u8> {
    // SAFETY: the job ended, and what the runtime gives is a live array of `u8`.
    unsafe { bytes_of(NonNull::new(rt_ffi_finish(id, HEAP)).expect("an array")).to_vec() }
}

#[test]
fn a_text_and_some_bytes_are_copied() {
    let _core = start_jobs();
    // SAFETY: the bytes are alive during the calls, and what the runtime gives is alive after them.
    unsafe {
        let text = rt_ffi_text("año".as_ptr(), 4, HEAP);
        assert_eq!(string_object::bytes(NonNull::new(text).expect("a string")), "año".as_bytes());
        let bytes = rt_ffi_bytes([1, 2, 3].as_ptr(), 3, HEAP);
        assert_eq!(bytes_of(NonNull::new(bytes).expect("an array")), [1, 2, 3]);
        let empty = rt_ffi_bytes(ptr::null(), 0, HEAP);
        assert_eq!(bytes_of(NonNull::new(empty).expect("an array")), [0_u8; 0]);
    }
}

#[test]
fn a_blocking_job_settles_its_promise_when_it_ends() {
    let _core = start_jobs();
    let job = start(&BLOCKING, "left", None);
    wait(job);
    Heap::collect(CollectKind::Major);
    assert_eq!(ENDED.get(), 0);
    step();
    assert_eq!(ENDED.get(), 1);
    assert_eq!(finished(job), b"left");
}

#[test]
fn an_async_job_is_polled_until_it_ends() {
    let _core = start_jobs();
    let job = start(&ASYNC, "left", None);
    wait(job);
    let mut idle = pin!(Idle);
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..2 {
        step();
        assert_eq!((ENDED.get(), idle.as_mut().poll(&mut context)), (0, Poll::Pending));
    }
    step();
    assert_eq!((ENDED.get(), idle.as_mut().poll(&mut context)), (1, Poll::Ready(())));
    assert_eq!(finished(job), b"left");
}

#[test]
fn a_job_throws_its_error_and_the_one_of_a_full_pool() {
    let _core = start_jobs();
    let failed = start(&BLOCKING, "wrong", Some("ERR_IMAGE"));
    wait(failed);
    step();
    IS_FULL.set(true);
    let refused = start(&BLOCKING, "left", None);
    wait(refused);
    step();
    IS_FULL.set(false);
    let thrown = |job| {
        // SAFETY: the job ended, and it is inside a `catch`.
        let error = caught(|| _ = unsafe { rt_ffi_finish(job, HEAP) }).expect("it throws");
        // SAFETY: a live error, whose texts are live strings.
        unsafe {
            let error: &ErrorObject = error.cast().as_ref();
            [error.code, error.message].map(|text| string_object::bytes(NonNull::new(text).expect("a string")).to_vec())
        }
    };
    assert_eq!(thrown(failed), [b"ERR_IMAGE".to_vec(), b"wrong".to_vec()]);
    assert_eq!(thrown(refused), [b"ERR_NATIVE".to_vec(), b"the pool is full".to_vec()]);
}

#[test]
fn a_core_that_ends_frees_the_jobs_that_nobody_waits_for() {
    let core = start_jobs();
    let before = FREED.load(Ordering::SeqCst);
    start(&ASYNC, "left", None);
    drop(core);
    assert!(FREED.load(Ordering::SeqCst) > before);
}
