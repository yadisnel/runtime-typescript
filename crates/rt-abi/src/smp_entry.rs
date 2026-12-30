//! The messages between cores (030 FR-002): the program sends a list of functions as a [`Parcel`], and the core that it
//! goes to makes it again in its heap. The runtime gives the queues; each core takes what came in the order it came.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_gc::generations::write_barrier;
use rt_gc::object::header;
use rt_gc::{Heap, Roots};

use crate::alloc::grow;
use crate::array::Array;
use crate::clone_entry::{Failure, OBJECTS};
use crate::entry::{EntryPoint, named, object, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::parcel::Parcel;
use crate::promise::resolve;
use crate::unwind::throwing;

/// What the runtime does for the messages.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// The number of the current core.
    pub id: fn() -> u32,
    /// How many cores there are.
    pub count: fn() -> u32,
    /// Calls [`receive`] with the parcel on the core of that number, or [`lost`] here when that core has stopped.
    pub send: fn(u32, Parcel),
}

/// What [`rt_core_next`] gives when nothing came, when a parcel did, and once the modules of the core are initialized.
const NOTHING: i32 = -1;
const PARCEL: i32 = -2;
const STARTED: i32 = -3;

static HOST: OnceLock<Host> = OnceLock::new();

/// Something that came.
enum Come {
    Parcel(Parcel),
    /// The core of this number has stopped, and did not get what was sent to it.
    Lost(u32),
    /// The modules of this core are initialized.
    Started,
}

thread_local! {
    static INBOX: RefCell<VecDeque<Come>> = const { RefCell::new(VecDeque::new()) };
    /// The promise of who waits for something to come.
    static WAITING: Cell<Option<NonNull<u8>>> = const { Cell::new(None) };
    /// How many answers the core waits for.
    static ASKED: Cell<i32> = const { Cell::new(0) };
    static IDLE: RefCell<Vec<Waker>> = const { RefCell::new(Vec::new()) };
}

/// Sets the host, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the messages between cores is set twice");
}

fn host() -> Host {
    *HOST.get().expect("a host for the messages between cores")
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    if let Some(promise) = WAITING.get() {
        // SAFETY: a live promise when the wait started, and kept alive since then.
        unsafe { roots.value(promise.as_ptr()) };
    }
}

pub(crate) fn stop() {
    INBOX.with_borrow_mut(VecDeque::clear);
    WAITING.set(None);
    ASKED.set(0);
    wake_idle();
}

fn wake_idle() {
    IDLE.with_borrow_mut(std::mem::take).into_iter().for_each(Waker::wake);
}

/// Keeps `parcel` for the current core and wakes who waits for it; then it calls `run_microtasks`.
pub fn receive(parcel: Parcel, run_microtasks: impl FnOnce()) {
    come(Come::Parcel(parcel), run_microtasks);
}

/// Tells the current core that `core` has stopped without what it was sent; then it calls `run_microtasks`.
pub fn lost(core: u32, run_microtasks: impl FnOnce()) {
    come(Come::Lost(core), run_microtasks);
}

/// Tells the current core that its modules are initialized: from now on it may run the calls of the other cores. Then it
/// calls `run_microtasks`.
pub fn started(run_microtasks: impl FnOnce()) {
    come(Come::Started, run_microtasks);
}

fn come(what: Come, run_microtasks: impl FnOnce()) {
    INBOX.with_borrow_mut(|inbox| inbox.push_back(what));
    if let Some(promise) = WAITING.take() {
        // SAFETY: the roots kept the promise alive until now, and it has no value. It is in the heap, as its value.
        let settled = unsafe { resolve(promise, promise.as_ptr()) };
        debug_assert!(settled.is_ok(), "a promise without a value");
        run_microtasks();
    }
}

/// Whether the core waits for no answer.
#[must_use]
pub fn is_idle() -> bool {
    ASKED.get() == 0
}

/// Ready when the core waits for no answer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if is_idle() {
            return Poll::Ready(());
        }
        IDLE.with_borrow_mut(|idle| idle.push(context.waker().clone()));
        Poll::Pending
    }
}

/// The number of the current core.
#[unsafe(no_mangle)]
pub extern "C" fn rt_core_id() -> i32 {
    host_number((host().id)())
}

/// How many cores there are.
#[unsafe(no_mangle)]
pub extern "C" fn rt_core_count() -> i32 {
    host_number((host().count)())
}

fn host_number(number: u32) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

/// Adds `more`, which may be negative, to the answers that the core waits for: it does not end before they come.
#[unsafe(no_mangle)]
pub extern "C" fn rt_core_asked(more: i32) {
    ASKED.set(ASKED.get().saturating_add(more));
    if is_idle() {
        wake_idle();
    }
}

/// Settles `promise` when something comes, or now when something is there. Only one waits at a time.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_core_wait(promise: *mut u8) {
    if INBOX.with_borrow(VecDeque::is_empty) {
        WAITING.set(Some(object(promise)));
    } else {
        // SAFETY: the caller's contract.
        let settled = unsafe { resolve(object(promise), promise) };
        debug_assert!(settled.is_ok(), "a promise without a value");
    }
}

/// What came first: -2 for a parcel, which [`rt_core_take`] gives, the number of a core that has stopped, which this
/// takes, -3 once the modules of this core are initialized, which it takes too, or -1 for nothing.
#[unsafe(no_mangle)]
pub extern "C" fn rt_core_next() -> i32 {
    INBOX.with_borrow_mut(|inbox| match inbox.pop_front() {
        None => NOTHING,
        Some(Come::Lost(core)) => host_number(core),
        Some(Come::Started) => STARTED,
        Some(parcel) => {
            inbox.push_front(parcel);
            PARCEL
        }
    })
}

/// The number of the type of `list`, an array: that of its elements says which one it is.
///
/// # Safety
///
/// `list` is a live array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_core_kind(list: *mut u8) -> i32 {
    // SAFETY: the caller's contract.
    host_number(unsafe { header(object(list)) }.type_id())
}

fn refused(failure: Failure) -> *mut u8 {
    thrown(match failure {
        Failure::Made(failure) => string_error(failure),
        Failure::Kind(what) => {
            error(ErrorClass::Type, "ERR_NOT_SENDABLE", &format!("{what} cannot go to another core"))
        }
    })
}

unsafe extern "C" fn core_send(list: *mut u8, core: i32) -> *mut u8 {
    let to = u32::try_from(core).ok().filter(|core| *core < (host().count)());
    let Some(to) = to else {
        let message = format!("There is no core {core}: there are {}", (host().count)());
        return thrown(error(ErrorClass::Range, "ERR_OUT_OF_RANGE", &message));
    };
    // SAFETY: the contract of `rt_core_send`: a live list.
    match unsafe { Parcel::pack(object(list)) } {
        Ok(parcel) => {
            (host().send)(to, parcel);
            list
        }
        Err(failure) => refused(failure),
    }
}

/// Takes the parcel that came first, and puts the objects with fields that it has in `made`.
fn take(made: NonNull<u8>) -> Result<Option<NonNull<u8>>, Failure> {
    let first = INBOX.with_borrow_mut(|inbox| match inbox.pop_front() {
        Some(Come::Parcel(parcel)) => Some(parcel),
        Some(other) => {
            inbox.push_front(other);
            None
        }
        None => None,
    });
    let Some(parcel) = first else { return Ok(None) };
    let (list, with_fields) = parcel.unpack()?;
    let _alive = Heap::root(list);
    let count = i64::try_from(with_fields.len()).unwrap_or(i64::MAX);
    // SAFETY: the caller keeps `made`, an empty array of objects of the heap, and `list` reaches the objects.
    unsafe {
        grow(made, OBJECTS, count)?;
        let array = made.cast::<Array>().as_mut();
        for (at, part) in with_fields.iter().enumerate() {
            let place = array.elements.cast::<std::ffi::c_void>().cast::<*mut u8>().add(at);
            let _ = write_barrier(made, place.cast_const().cast(), part.as_ptr());
            place.write(part.as_ptr());
        }
        array.length = count;
    }
    Ok(Some(list))
}

unsafe extern "C" fn core_take(made: *mut u8) -> *mut u8 {
    match take(object(made)) {
        Ok(Some(list)) => list.as_ptr(),
        Ok(None) => panic!("nothing came from another core"),
        Err(failure) => refused(failure),
    }
}

throwing! {
    /// Sends a copy of the array `list` and of everything it reaches to `core`, and gives `list`. A core that does not
    /// exist throws a `RangeError` with code `ERR_OUT_OF_RANGE`, and a value without a copy a `TypeError` with code
    /// `ERR_NOT_SENDABLE`.
    fn rt_core_send(list: *mut u8, core: i32) -> *mut u8 = core_send;
}

throwing! {
    /// The array that came first from another core. The objects with fields that it reaches are added to `made`, an
    /// empty array of objects of the heap. Without one it ends the process: [`rt_core_next`] tells.
    fn rt_core_take(made: *mut u8) -> *mut u8 = core_take;
}

/// The functions of this module.
pub(crate) fn smp_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![
        rt_core_asked,
        rt_core_count,
        rt_core_id,
        rt_core_kind,
        rt_core_next,
        rt_core_send,
        rt_core_take,
        rt_core_wait
    ]
    .into_iter()
}
