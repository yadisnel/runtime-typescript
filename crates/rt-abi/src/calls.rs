//! The calls of the modules of `std/` to their native crates (`contracts/api-rt-abi-calls.md`). The program makes a
//! call, gives it its arguments and waits for its promise; the crate of the module gets an [`Asked`] and ends the call
//! with [`finish`].
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_gc::header::Region;
use rt_gc::object::kind;
use rt_gc::{Heap, OutOfMemory, RootHandle};

use crate::alloc::{new_array, region};
use crate::bytes::{bytes_of, resize};
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::{memory_error, string_error};
use crate::microtasks;
use crate::promise::resolve;
use crate::request_entry::Left;
use crate::string_methods::{list_of, new_string};
pub use crate::table::Table;
use crate::turns::Owner;
use crate::unwind::throwing;
use crate::url_entry::text;

/// The integers that the arguments of a call have room for from the first one: few calls have more.
const NUMBERS: usize = 16;
/// An element of an array of `u8`.
const BYTE: (u32, u32) = (kind::RAW, 1);

/// What happens to an operation when nobody waits for its request, or when the request ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AtEnd {
    /// It goes on while the code of the request does, and is forgotten with the request.
    #[default]
    Stops,
    /// It stops and fails with [`Left::answer`], so that the program gives back what it holds. The request waits for that.
    Follows,
    /// It cannot stop in the middle: the request waits for it.
    Finishes,
    /// It gives something back. As the one before, and it runs also when the request has no time for more.
    Closes,
}

impl AtEnd {
    /// The rule of a module whose operations all stop.
    #[must_use]
    pub fn stops(_: &Asked) -> Self {
        Self::Stops
    }
}

/// The operations of a native module.
#[derive(Clone, Copy, Debug)]
pub struct Module {
    /// Starts an operation, whose call ends with [`finish`], now or later.
    pub start: fn(Asked),
    /// Runs an operation that never waits.
    pub now: fn(Asked) -> Ended,
    /// Closes what the program left open in a core that ends.
    pub stop: fn(),
    /// What happens to an operation that waits when its request ends.
    pub at_end: fn(&Asked) -> AtEnd,
}

impl Module {
    /// The address that the function `rt_<name>_module` of a crate gives.
    #[must_use]
    pub fn address(&'static self) -> i64 {
        i64::try_from(std::ptr::from_ref(self).expose_provenance()).unwrap_or_default()
    }
}

/// What the program asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The number of the call.
    pub id: i64,
    /// The operation of the module.
    pub operation: i64,
    /// The integers, in order.
    pub numbers: Vec<i64>,
    /// The texts, in order.
    pub texts: Vec<String>,
    /// The bytes, in order.
    pub bytes: Vec<Vec<u8>>,
}

impl Asked {
    /// The arguments, to read them in order.
    #[must_use]
    pub fn arguments(self) -> Arguments {
        Arguments { numbers: self.numbers.into_iter(), texts: self.texts.into_iter(), bytes: self.bytes.into_iter() }
    }
}

/// The arguments of a call in the order that its module gives them. One that is missing is 0 or empty.
#[derive(Debug, Default)]
pub struct Arguments {
    numbers: std::vec::IntoIter<i64>,
    texts: std::vec::IntoIter<String>,
    bytes: std::vec::IntoIter<Vec<u8>>,
}

impl Arguments {
    /// The next integer.
    pub fn number(&mut self) -> i64 {
        self.numbers.next().unwrap_or_default()
    }

    /// The next integer, or nothing when it is not a `T`, as the -1 of one that the program did not give.
    pub fn given<T: TryFrom<i64>>(&mut self) -> Option<T> {
        T::try_from(self.number()).ok()
    }

    /// Whether the next integer is not 0.
    pub fn flag(&mut self) -> bool {
        self.number() != 0
    }

    /// The next text.
    pub fn text(&mut self) -> String {
        self.texts.next().unwrap_or_default()
    }

    /// The texts that are left.
    pub fn texts(&mut self) -> Vec<String> {
        self.texts.by_ref().collect()
    }

    /// The next bytes.
    pub fn data(&mut self) -> Vec<u8> {
        self.bytes.next().unwrap_or_default()
    }
}

/// Bytes of an answer.
#[derive(Debug)]
pub enum Buffer {
    /// Outside the heap: the program gets a copy.
    Outside(Vec<u8>),
    /// An array of `u8` of the heap, which the program gets.
    Array(RootHandle),
}

/// What an operation gives, or why it failed.
#[derive(Debug, Default)]
pub struct Answer {
    /// The integers, in order.
    pub numbers: Vec<i64>,
    /// The texts, in order.
    pub texts: Vec<String>,
    /// The bytes, in order.
    pub bytes: Vec<Buffer>,
}

impl Answer {
    /// An answer of integers.
    #[must_use]
    pub fn of_numbers(numbers: Vec<i64>) -> Self {
        Self { numbers, ..Self::default() }
    }

    /// An answer of texts.
    #[must_use]
    pub fn of_texts(texts: Vec<String>) -> Self {
        Self { texts, ..Self::default() }
    }

    /// An answer of some bytes, which are not in the heap, and how many they are.
    #[must_use]
    pub fn of_bytes(bytes: Vec<u8>) -> Self {
        let count = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        Self { numbers: vec![count], bytes: vec![Buffer::Outside(bytes)], ..Self::default() }
    }
}

/// How an operation ended. The answer of one that failed says why.
pub type Ended = Result<Answer, Answer>;

enum State {
    /// It gets its arguments.
    New(&'static Module, Asked),
    /// Its operation runs. The waker is of who waits for its cancellation.
    Started(RootHandle, Option<Waker>),
    Ended(Ended),
}

struct Call {
    owner: Owner,
    state: State,
    /// Whether the program goes on until it ends.
    is_work: bool,
    at_end: AtEnd,
    /// Why it has to stop.
    left: Option<Left>,
}

#[derive(Default)]
struct Calls {
    /// In the order of their numbers.
    all: BTreeMap<i64, Call>,
    /// Those of each request: one that ends looks at no other's.
    owned: BTreeSet<(Owner, i64)>,
    /// How many have started and not ended.
    started: usize,
    /// Who waits for the last one to end.
    idle: Vec<Waker>,
    /// The modules that the program has called.
    modules: Vec<&'static Module>,
    /// The requests that have no time for more operations, and why.
    refused: BTreeMap<Owner, Left>,
    /// Who waits for the operations of each request.
    settling: BTreeMap<Owner, Waker>,
    /// Who waits for the code of each request.
    running: BTreeMap<Owner, Waker>,
}

impl Calls {
    /// The numbers of the calls of the request `owner`.
    fn of_request(&self, owner: Owner) -> Vec<i64> {
        self.owned.range((owner, 0)..=(owner, i64::MAX)).map(|(_, id)| *id).collect()
    }

    /// Whether the request `owner` may not leave in the middle one of its operations that run.
    fn holds(&self, owner: Owner) -> bool {
        let is_held = |call: &Call| call.at_end != AtEnd::Stops && matches!(call.state, State::Started(..));
        self.owned.range((owner, 0)..=(owner, i64::MAX)).any(|(_, id)| self.all.get(id).is_some_and(is_held))
    }

    /// Ends the call `id`, when it has started, and gives its promise.
    fn end(&mut self, id: i64, ended: Ended) -> Option<RootHandle> {
        let call = self.all.get_mut(&id).filter(|call| matches!(call.state, State::Started(..)))?;
        let State::Started(promise, waker) = std::mem::replace(&mut call.state, State::Ended(ended)) else {
            return None;
        };
        let (owner, is_work) = (call.owner, call.is_work);
        self.stopped(owner, is_work, waker);
        Some(promise)
    }

    /// Counts one started call of `owner` less, and wakes its operation and who waits for the last one.
    fn stopped(&mut self, owner: Owner, is_work: bool, waker: Option<Waker>) {
        self.started -= usize::from(is_work);
        waker.into_iter().for_each(Waker::wake);
        self.settling.remove(&owner).into_iter().for_each(Waker::wake);
        if self.started == 0 {
            self.idle.drain(..).for_each(Waker::wake);
        }
    }

    fn remove(&mut self, id: i64) {
        let Some(Call { owner, state, is_work, .. }) = self.all.remove(&id) else { return };
        self.owned.remove(&(owner, id));
        if let State::Started(_, waker) = state {
            self.stopped(owner, is_work, waker);
        }
    }
}

/// An operation of a thread without a core, which gives nothing when its call is cancelled.
type Waiting = Pin<Box<dyn Future<Output = Option<Ended>>>>;

/// What looks at each operation before it runs.
pub type Guard = fn(&'static Module, &Asked);

static GUARD: OnceLock<Guard> = OnceLock::new();

/// Sets what looks at each operation before it runs, in the worker of a build, which ends there for one that it does not
/// have.
///
/// # Panics
///
/// When it is set already.
pub fn set_guard(guard: Guard) {
    assert!(GUARD.set(guard).is_ok(), "the guard of the calls is set twice");
}

fn guarded(module: &'static Module, asked: &Asked) {
    if let Some(guard) = GUARD.get() {
        guard(module, asked);
    }
}

thread_local! {
    /// The operations that wait, by their calls.
    static WAITING: RefCell<Vec<(i64, Waiting)>> = const { RefCell::new(Vec::new()) };
    static CALLS: RefCell<Calls> = RefCell::default();
    /// The number of the last call. None is used twice.
    static LAST: Cell<i64> = const { Cell::new(0) };
}

/// Ends the call `id` with what its operation gives, and settles its promise. The microtasks are for the caller to run.
/// `false` when the call was cancelled or its request has ended.
pub fn finish(id: i64, ended: Ended) -> bool {
    let Some(promise) = CALLS.with_borrow_mut(|calls| calls.end(id, ended)) else { return false };
    let promise = promise.object();
    // SAFETY: the handle kept the promise until now, and it has no value. It is in the heap, as its value.
    let settled = unsafe { resolve(promise, promise.as_ptr()) };
    debug_assert!(settled.is_ok(), "a promise without a value");
    true
}

/// Runs an operation that never waits, as those of the system that block, and ends its call. One that waits fails.
pub fn finish_now(id: i64, operation: impl Future<Output = Ended>) {
    let ended = pin!(operation).poll(&mut Context::from_waker(Waker::noop()));
    finish(id, if let Poll::Ready(ended) = ended { ended } else { Err(Answer::default()) });
}

/// Runs an operation of a thread without a core that may wait, and ends its call as soon as it can: now, or in one of the
/// calls of [`go_on`].
pub fn finish_later(id: i64, operation: impl Future<Output = Ended> + 'static) {
    let mut operation: Waiting = Box::pin(unless_cancelled(id, operation));
    match operation.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => {
            _ = ended.map(|ended| finish(id, ended));
        }
        Poll::Pending => WAITING.with_borrow_mut(|all| all.push((id, operation))),
    }
}

/// Goes on with what [`finish_later`] left waiting, and says whether any of it has ended. The microtasks are for the caller
/// to run.
pub fn go_on() -> bool {
    let (mut has_ended, mut left) = (false, Vec::new());
    for (id, mut operation) in WAITING.take() {
        match operation.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(ended) => {
                has_ended = true;
                _ = ended.map(|ended| finish(id, ended));
            }
            Poll::Pending => left.push((id, operation)),
        }
    }
    WAITING.with_borrow_mut(|all| all.append(&mut left));
    has_ended
}

/// Makes the call `id`, which has started, of the core, and lets the program end while it waits.
pub fn set_aside(id: i64) {
    CALLS.with_borrow_mut(|calls| {
        let call = calls.all.get_mut(&id).filter(|call| call.is_work && matches!(call.state, State::Started(..)));
        if let Some(call) = call {
            let owner = std::mem::replace(&mut call.owner, Owner::CORE);
            call.is_work = false;
            calls.owned.remove(&(owner, id));
            calls.stopped(owner, true, None);
        }
    });
}

/// Stops the operations of the request `owner` that follow it, because of `left`. Those that start later run: the program
/// may have something to undo.
pub fn leave(owner: Owner, left: Left) {
    if owner == Owner::CORE {
        return;
    }
    CALLS.with_borrow_mut(|calls| {
        for id in calls.of_request(owner) {
            let Some(call) = calls.all.get_mut(&id).filter(|call| call.at_end == AtEnd::Follows) else { continue };
            if let State::Started(_, waker) = &mut call.state {
                call.left.get_or_insert(left);
                waker.take().into_iter().for_each(Waker::wake);
            }
        }
    });
}

/// The same, and the operations that the request starts from now on fail too, but those that give something back.
pub fn refuse(owner: Owner, left: Left) {
    leave(owner, left);
    CALLS.with_borrow_mut(|calls| _ = calls.refused.entry(owner).or_insert(left));
}

/// Wakes who waits for the code of a request, now that all that could run has run.
pub(crate) fn code_ran() {
    CALLS.with_borrow_mut(|calls| std::mem::take(&mut calls.running).into_values().for_each(Waker::wake));
}

/// Waits until no operation of the request `owner` runs that it may not leave in the middle, and none of its code waits to
/// run: after an operation it may start another one, or give something back. One waits for each request.
pub async fn settled(owner: Owner) {
    poll_fn(|context| {
        CALLS.with_borrow_mut(|calls| {
            let waiting = if calls.holds(owner) {
                &mut calls.settling
            } else if microtasks::has_code_of(owner) {
                &mut calls.running
            } else {
                return Poll::Ready(());
            };
            waiting.insert(owner, context.waker().clone());
            Poll::Pending
        })
    })
    .await;
}

/// Forgets the calls of `owner`, a request that has ended, and stops their operations.
pub fn end_of(owner: Owner) {
    CALLS.with_borrow_mut(|calls| {
        for id in calls.of_request(owner) {
            calls.remove(id);
        }
        calls.refused.remove(&owner);
        calls.settling.remove(&owner);
        calls.running.remove(&owner);
    });
}

/// Forgets every call of the core and stops the modules, before its heap ends.
pub(crate) fn stop() {
    CALLS.with_borrow_mut(|calls| {
        while let Some((&id, _)) = calls.all.first_key_value() {
            calls.remove(id);
        }
    });
    // A module may end what it left open with a call of its own.
    for module in CALLS.with_borrow_mut(|calls| std::mem::take(&mut calls.modules)) {
        (module.stop)();
    }
}

/// Ready when nothing waits for the call any more: it was cancelled, or its request ended.
#[derive(Clone, Copy, Debug)]
pub struct Cancelled(pub i64);

impl Future for Cancelled {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        CALLS.with_borrow_mut(|calls| match calls.all.get_mut(&self.0).map(|call| &mut call.state) {
            Some(State::Started(_, waker)) => {
                *waker = Some(context.waker().clone());
                Poll::Pending
            }
            _ => Poll::Ready(()),
        })
    }
}

/// What `operation` gives, or nothing when the call `id` is cancelled or its request ends, which drop the operation. It looks
/// at the call first: an operation that ended after that would leave what it opened to nobody. One that follows a request
/// that nobody waits for fails with the reason.
pub async fn unless_cancelled(id: i64, operation: impl Future<Output = Ended>) -> Option<Ended> {
    let (mut operation, mut cancelled) = (pin!(operation), pin!(Cancelled(id)));
    poll_fn(|context| {
        if cancelled.as_mut().poll(context).is_ready() {
            return Poll::Ready(None);
        }
        match CALLS.with_borrow(|calls| calls.all.get(&id).and_then(|call| call.left)) {
            Some(left) => Poll::Ready(Some(Err(left.answer()))),
            None => operation.as_mut().poll(context).map(Some),
        }
    })
    .await
}

/// Whether no operation of the core is running.
#[must_use]
pub fn is_idle() -> bool {
    CALLS.with_borrow(|calls| calls.started == 0)
}

/// Ready when no operation of the core is running.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        CALLS.with_borrow_mut(|calls| {
            if calls.started == 0 {
                return Poll::Ready(());
            }
            calls.idle.push(context.waker().clone());
            Poll::Pending
        })
    }
}

/// Calls `f` with the arguments of the call `id`, when it has not started.
fn with_new(id: i64, f: impl FnOnce(&mut Asked)) {
    CALLS.with_borrow_mut(|calls| {
        if let Some(Call { state: State::New(_, asked), .. }) = calls.all.get_mut(&id) {
            f(asked);
        }
    });
}

/// Calls `f` with the answer of the call `id`; the default value when it has none.
fn with_answer<R: Default>(id: i64, f: impl FnOnce(&mut Answer) -> R) -> R {
    CALLS.with_borrow_mut(|calls| match calls.all.get_mut(&id).map(|call| &mut call.state) {
        Some(State::Ended(Ok(answer) | Err(answer))) => f(answer),
        _ => R::default(),
    })
}

fn at<T>(list: &[T], place: i64) -> Option<&T> {
    usize::try_from(place).ok().and_then(|place| list.get(place))
}

/// A new call of the operation `operation` of the module at the address `module`.
///
/// # Safety
///
/// `module` is what [`Module::address`] gave.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_call_new(module: i64, operation: i64) -> i64 {
    let address = usize::try_from(module).unwrap_or_default();
    // SAFETY: the caller's contract: a module that is there until the process ends.
    let module: &'static Module = unsafe { &*std::ptr::with_exposed_provenance(address) };
    let id = LAST.get() + 1;
    LAST.set(id);
    let state = State::New(module, Asked { id, operation, ..Asked::default() });
    CALLS.with_borrow_mut(|calls| {
        if !calls.modules.iter().any(|known| std::ptr::eq(*known, module)) {
            calls.modules.push(module);
        }
        let owner = Owner::current();
        if owner != Owner::CORE {
            calls.owned.insert((owner, id));
        }
        calls.all.insert(id, Call { owner, state, is_work: true, at_end: AtEnd::Stops, left: None });
    });
    id
}

/// Adds an integer to the arguments of the call `id`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_put_number(id: i64, value: i64) {
    with_new(id, |asked| {
        if asked.numbers.is_empty() {
            asked.numbers.reserve(NUMBERS);
        }
        asked.numbers.push(value);
    });
}

/// Adds a text to the arguments of the call `id`.
///
/// # Safety
///
/// `value` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_call_put_text(id: i64, value: *mut u8) {
    // SAFETY: the caller's contract.
    let value = unsafe { text(value) }.into_owned();
    with_new(id, |asked| asked.texts.push(value));
}

/// Adds the bytes from `start` to `end` to the arguments of the call `id`.
///
/// # Safety
///
/// `bytes` is a live array of `u8` with bytes from `start` to `end`.
///
/// # Panics
///
/// If `start` or `end` is negative.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_call_put_bytes(id: i64, bytes: *mut u8, start: i64, end: i64) {
    let place = |at: i64| usize::try_from(at).expect("rt: compiled code passed a negative place");
    // SAFETY: the caller's contract; nothing writes the array during the copy.
    let part = unsafe { &bytes_of(object(bytes))[place(start)..place(end)] }.to_vec();
    with_new(id, |asked| asked.bytes.push(part));
}

/// Takes the arguments of the call `id`, which goes to the state that `next` gives.
fn taken(id: i64, next: impl FnOnce() -> State) -> Option<(&'static Module, Asked)> {
    CALLS.with_borrow_mut(|calls| {
        let call = calls.all.get_mut(&id).filter(|call| matches!(call.state, State::New(..)))?;
        let State::New(module, asked) = std::mem::replace(&mut call.state, next()) else { return None };
        if matches!(call.state, State::Started(..)) {
            calls.started += 1;
        }
        Some((module, asked))
    })
}

/// Notes the rule of the call `id`, and says why it may not run when its request has no time for it.
fn ruled(id: i64, at_end: AtEnd) -> Option<Left> {
    CALLS.with_borrow_mut(|calls| {
        let call = calls.all.get_mut(&id)?;
        call.at_end = at_end;
        let owner = call.owner;
        let may_run = matches!(at_end, AtEnd::Stops | AtEnd::Closes);
        calls.refused.get(&owner).filter(|_| !may_run).copied()
    })
}

/// Starts the call `id`, whose end settles `promise`.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_call_start(promise: *mut u8, id: i64) {
    let kept = Heap::root(object(promise));
    let Some((module, asked)) = taken(id, || State::Started(kept, None)) else { return };
    guarded(module, &asked);
    let at_end = (module.at_end)(&asked);
    match ruled(id, at_end) {
        Some(left) => _ = finish(id, Err(left.answer())),
        None => (module.start)(asked),
    }
}

/// Runs the call `id`, whose operation never waits.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_now(id: i64) {
    let Some((module, asked)) = taken(id, || State::Ended(Err(Answer::default()))) else { return };
    guarded(module, &asked);
    let ended = (module.now)(asked);
    CALLS.with_borrow_mut(|calls| {
        if let Some(call) = calls.all.get_mut(&id) {
            call.state = State::Ended(ended);
        }
    });
}

/// Ends the call `id` as a failed one with an empty answer, when it runs.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_cancel(id: i64) {
    finish(id, Err(Answer::default()));
}

/// Whether the operation of the call `id` failed.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_failed(id: i64) -> u8 {
    CALLS.with_borrow(|calls| calls.all.get(&id).is_some_and(|call| matches!(call.state, State::Ended(Err(_)))).into())
}

/// The integer at `place` in the answer of the call `id`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_number(id: i64, place: i64) -> i64 {
    with_answer(id, |answer| at(&answer.numbers, place).copied().unwrap_or_default())
}

unsafe extern "C" fn answered_text(id: i64, place: i64, to: u8) -> *mut u8 {
    let shown = with_answer(id, |answer| at(&answer.texts, place).cloned().unwrap_or_default());
    or_throw(new_string(shown.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn answered_texts(id: i64, to: u8) -> *mut u8 {
    let texts = with_answer(id, |answer| answer.texts.clone());
    or_throw(list_of(&texts, region(to)), string_error)
}

/// An array of `u8` with a copy of `data`.
fn array_of(data: &[u8], to: Region) -> Result<NonNull<u8>, OutOfMemory> {
    let length = i64::try_from(data.len()).map_err(|_| OutOfMemory { size: data.len() })?;
    let array = new_array(kind::ARRAY, BYTE, length, to)?;
    // SAFETY: a new array with room for the bytes, which nothing else has.
    unsafe {
        resize(array, length);
        bytes_of(array).copy_from_slice(data);
    }
    Ok(array)
}

unsafe extern "C" fn answered_bytes(id: i64, place: i64, to: u8) -> *mut u8 {
    let empty = || Buffer::Outside(Vec::new());
    let buffer = with_answer(id, |answer| {
        let buffer = usize::try_from(place).ok().and_then(|place| answer.bytes.get_mut(place));
        buffer.map(|buffer| std::mem::replace(buffer, empty()))
    });
    match buffer.unwrap_or_else(empty) {
        Buffer::Outside(data) => or_throw(array_of(&data, region(to)), memory_error),
        // Nothing allocates between the end of the handle and the return.
        Buffer::Array(array) => array.object().as_ptr(),
    }
}

/// Forgets the call `id`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_call_end(id: i64) {
    CALLS.with_borrow_mut(|calls| calls.remove(id));
}

throwing! {
    /// The text at `place` in the answer of the call `id`.
    fn rt_call_text(id: i64, place: i64, region: u8) -> *mut u8 = answered_text;
}
throwing! {
    /// The texts of the answer of the call `id`.
    fn rt_call_texts(id: i64, region: u8) -> *mut u8 = answered_texts;
}
throwing! {
    /// The bytes at `place` in the answer of the call `id`, which gives them once.
    fn rt_call_bytes(id: i64, place: i64, region: u8) -> *mut u8 = answered_bytes;
}

/// The functions of this module.
pub(crate) fn call_entry_points() -> [EntryPoint; 13] {
    named![
        rt_call_bytes,
        rt_call_cancel,
        rt_call_end,
        rt_call_failed,
        rt_call_new,
        rt_call_now,
        rt_call_number,
        rt_call_put_bytes,
        rt_call_put_number,
        rt_call_put_text,
        rt_call_start,
        rt_call_text,
        rt_call_texts
    ]
}
