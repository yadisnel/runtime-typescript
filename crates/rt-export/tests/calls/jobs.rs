//! The functions that give a promise: a thread runs the blocking ones and a loop polls the `async` ones.

use std::cell::RefCell;
use std::ffi::c_void;
use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::{ptr, slice, thread};

use rt::shim::{Outcome, Table, Waking};

use super::exported::Size;
use super::runtime::{Array, Error, Text};

unsafe extern "C-unwind" {
    fn rt_ffi_calls_thumbnail_later(png: *const u8, start: i64, length: i64, name: *const u8, width: u32) -> i64;
    fn rt_ffi_calls_echoed(text: *const u8, times: u32) -> i64;
    fn rt_ffi_calls_size_of(text: *const u8) -> i64;
}

/// A job that a shim started.
struct Started {
    job: *mut c_void,
    table: *const Table,
}

thread_local! {
    /// The jobs by their numbers.
    static STARTED: RefCell<Vec<Option<Started>>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
extern "C-unwind" fn rt_ffi_start(job: *mut c_void, table: *const Table) -> i64 {
    STARTED.with_borrow_mut(|started| {
        started.push(Some(Started { job, table }));
        i64::try_from(started.len()).expect("few jobs") - 1
    })
}

/// The job of a number, which leaves the list.
fn started(number: i64) -> Started {
    let place = usize::try_from(number).expect("the number of a job");
    STARTED.with_borrow_mut(|started| started[place].take()).expect("a job that nobody took")
}

/// Lets the other tasks run once.
pub async fn turn() {
    let mut is_done = false;
    poll_fn(|context| {
        if is_done {
            return Poll::Ready(());
        }
        is_done = true;
        let waker = context.waker().clone();
        waker.wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// How many times the jobs asked for a poll, and how many uses there are of it.
#[derive(Default)]
struct Wakes {
    asked: AtomicUsize,
    used: AtomicUsize,
}

fn wakes<'a>(data: *const c_void) -> &'a Wakes {
    // SAFETY: the test keeps it until the job is dropped.
    unsafe { &*data.cast::<Wakes>() }
}

unsafe extern "C" fn clone(data: *const c_void) {
    wakes(data).used.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn wake(data: *const c_void) {
    wakes(data).asked.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn drop_use(data: *const c_void) {
    wakes(data).used.fetch_sub(1, Ordering::SeqCst);
}

/// The pointer of a job, for the thread of the pool.
struct Sent(*mut c_void);

// SAFETY: the job of a blocking function can go to another thread, which the shim checked with `Send`.
unsafe impl Send for Sent {}

impl Sent {
    fn job(self) -> *mut c_void {
        self.0
    }
}

/// Polls an `async` job to its end, and gives how many times it had to wait.
fn polled(job: *mut c_void, poll: unsafe extern "C" fn(*mut c_void, *const Waking) -> u8) -> usize {
    let state = Wakes::default();
    let waking = Waking { data: ptr::from_ref(&state).cast(), clone, wake, drop: drop_use };
    let mut waits = 0;
    // SAFETY: the job is of this thread.
    while unsafe { poll(job, &raw const waking) } == 0 {
        waits += 1;
        assert_eq!(state.asked.load(Ordering::SeqCst), waits, "a job that waits asks for a poll");
    }
    assert_eq!(state.used.load(Ordering::SeqCst), 0, "no waker is left");
    waits
}

/// Runs a job to its end, and gives what it left and how many times it had to wait.
fn ended(number: i64) -> (Result<Vec<u8>, Error>, usize) {
    let Started { job, table } = started(number);
    // SAFETY: a table never dies.
    let table = unsafe { &*table };
    if let Some(run) = table.run {
        let sent = Sent(job);
        // SAFETY: nobody else has the job until the thread ends.
        let work = move || unsafe { run(sent.job()) };
        thread::spawn(work).join().expect("the thread of the pool");
    }
    let waits = table.poll.map_or(0, |poll| polled(job, poll));
    let mut left = Outcome { start: ptr::null(), length: 0, code: ptr::null(), code_length: 0 };
    // SAFETY: the job ended, and is dropped once, after its outcome is copied.
    let result = unsafe {
        (table.outcome)(job, &raw mut left);
        let result = if left.code.is_null() {
            Ok(slice::from_raw_parts(left.start, left.length).to_vec())
        } else {
            Err(Error::from_parts((left.start, left.length), (left.code, left.code_length)))
        };
        (table.drop)(job);
        result
    };
    (result, waits)
}

#[test]
fn a_blocking_function_works_on_copies_in_another_thread() {
    let run = |name: &str, width: u32| {
        // SAFETY: the values have the layouts of the runtime; they die before the job runs.
        let number = unsafe {
            let (png, name) = (Array::new(vec![5, 6, 7]), Text::new(name));
            rt_ffi_calls_thumbnail_later(png.object(), 0, 3, name.object(), width)
        };
        ended(number).0
    };
    assert_eq!(run("a", 2), Ok(vec![5, 6]));
    assert_eq!(run("a", 0), Err(Error::new("0 × 1 is no size", "ERR_IMAGE_SIZE")));
    let broken = run("broken", 1).expect_err("a panic");
    assert_eq!(broken.code, "ERR_NATIVE_PANIC");
    assert!(broken.message.contains("the image is broken"), "{broken:?}");
}

#[test]
fn an_async_function_is_polled_until_it_ends() {
    let text = Text::new("hola");
    // SAFETY: the text has the layout of the runtime.
    let echoed = unsafe { rt_ffi_calls_echoed(text.object(), 3) };
    drop(text);
    assert_eq!(ended(echoed), (Ok(b"hola".to_vec()), 3));
}

#[test]
fn an_async_function_gives_a_value_or_an_error() {
    // SAFETY: the texts have the layout of the runtime.
    let of = |text: &str| ended(unsafe { rt_ffi_calls_size_of(Text::new(text).object()) }).0;
    assert_eq!(of("a").map(|bytes| rt::shim::decoded::<Size>(&bytes)), Ok(Size { width: 1, height: 2 }));
    assert_eq!(of(""), Err(Error::new("no text", "ERR_NATIVE")));
}

#[test]
fn a_job_that_never_ran_is_freed() {
    let text = Text::new("hola");
    // SAFETY: the text has the layout of the runtime, and the job is dropped once.
    unsafe {
        let Started { job, table } = started(rt_ffi_calls_echoed(text.object(), 3));
        ((*table).drop)(job);
    }
}
