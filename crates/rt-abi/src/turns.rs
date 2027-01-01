//! The turns of compiled code. A turn is a piece of synchronous code and the microtasks after it. It
//! has a stack of its own, and it belongs to a request or to the core. When the reactor asks for the core, the turn is
//! parked, and until it goes on no other code of its owner runs: its microtasks wait here.

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use rt_gc::{Arena, ArenaId, ArenaPins, Heap, TaskContext};

use crate::microtasks::{self, Queue};
use crate::stack;

/// The turns a core parks at once. Each one keeps its stack, so there is a limit; above it a turn does not yield.
pub const MAX_PARKED: usize = 32;

/// Who a turn belongs to: a request, or the core for the code of no request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Owner(u64);

impl Owner {
    /// The core, for what belongs to no request, as the initialization of the modules does.
    pub const CORE: Self = Self(0);

    /// A new request of this core.
    #[must_use]
    pub fn request() -> Self {
        LAST.set(LAST.get() + 1);
        Self(LAST.get())
    }

    /// The owner of the running code.
    #[must_use]
    pub fn current() -> Self {
        OWNER.get()
    }

    /// Whether a turn of this owner is parked.
    #[must_use]
    pub fn is_parked(self) -> bool {
        PARKED.with_borrow(|parked| parked.iter().any(|turn| turn.owner == self))
    }

    /// Ready when no turn of this owner is parked, so another one can start.
    #[must_use]
    pub fn free(self) -> Free {
        Free(self)
    }
}

/// Whether a turn of any owner is parked in this core.
#[must_use]
pub fn is_any_parked() -> bool {
    PARKED.with_borrow(|parked| !parked.is_empty())
}

/// The future of [`Owner::free`].
#[derive(Debug)]
pub struct Free(Owner);

impl Future for Free {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        PARKED.with_borrow_mut(|parked| {
            let Some(turn) = parked.iter_mut().find(|turn| turn.owner == self.0) else { return Poll::Ready(()) };
            turn.waiting.push(context.waker().clone());
            Poll::Pending
        })
    }
}

/// A parked turn.
struct Parked {
    owner: Owner,
    /// The microtasks of its owner, which run after its synchronous code.
    queue: Queue,
    /// Who waits to start another turn of its owner.
    waiting: Vec<Waker>,
}

/// The code that the running turn goes back to.
struct Outside {
    context: TaskContext,
    lowest: usize,
    owner: Owner,
    /// What has kept the arenas of the turn since it was last parked.
    pins: ArenaPins,
}

thread_local! {
    /// The last request of the core.
    static LAST: Cell<u64> = const { Cell::new(0) };
    static OWNER: Cell<Owner> = const { Cell::new(Owner::CORE) };
    /// The state struct of the `async` function that goes on in the running microtask, or null.
    static RUNNING: Cell<*mut u8> = const { Cell::new(std::ptr::null_mut()) };
    /// The number that the program gave the running code, as the span that it belongs to; 0 at first.
    static CONTEXT: Cell<i64> = const { Cell::new(0) };
    static OUTSIDE: RefCell<Option<Outside>> = const { RefCell::new(None) };
    static PARKED: RefCell<Vec<Parked>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` as the code of `owner`, with the number `context`: that of the `async` function with the state struct `state`,
/// unless it is null.
pub(crate) fn owned<R>(owner: Owner, context: i64, state: *mut u8, f: impl FnOnce() -> R) -> R {
    let before = (OWNER.replace(owner), CONTEXT.replace(context), RUNNING.replace(state));
    let result = f();
    OWNER.set(before.0);
    CONTEXT.set(before.1);
    RUNNING.set(before.2);
    result
}

/// The number of the running code.
pub(crate) fn context() -> i64 {
    CONTEXT.get()
}

/// Gives the running code another number, and gives the one it had.
pub(crate) fn replace_context(context: i64) -> i64 {
    CONTEXT.replace(context)
}

/// The state struct of the `async` function that goes on in the running microtask, or null.
pub(crate) fn running() -> *mut u8 {
    RUNNING.get()
}

/// Whether the running code is that of a turn.
#[must_use]
pub fn is_running() -> bool {
    OUTSIDE.with_borrow(Option::is_some)
}

/// Runs a turn of `owner` on the stack in use, of which `room` bytes are left: `f` and then the microtasks, until there
/// are none that can run.
///
/// # Panics
///
/// Inside another turn, or while a turn of `owner` is parked.
pub fn run<R>(owner: Owner, room: usize, f: impl FnOnce() -> R) -> R {
    assert!(!owner.is_parked(), "a turn starts while another one of its owner is parked");
    in_turn(owner, room, f)
}

/// Runs the microtasks in a turn on the stack in use, of which `room` bytes are left. Each one belongs to its own owner.
///
/// # Panics
///
/// Inside another turn.
pub fn run_microtasks(room: usize) {
    in_turn(Owner::CORE, room, || {});
}

fn in_turn<R>(owner: Owner, room: usize, f: impl FnOnce() -> R) -> R {
    let base = 0_u128;
    let base = (&raw const base).wrapping_add(1).cast::<u8>();
    let context = TaskContext::current();
    // SAFETY: the frames of the turn are below this one, which waits for them, and `Outside` has the stack before it.
    unsafe { Heap::set_stack(base) };
    let lowest = stack::replace_lowest(base.addr().saturating_sub(room));
    let outside = Outside { context, lowest, owner: OWNER.replace(owner), pins: ArenaPins::default() };
    OUTSIDE.with_borrow_mut(|current| assert!(current.replace(outside).is_none(), "a turn starts inside another one"));
    let number = CONTEXT.replace(0);
    let result = f();
    // Each microtask has the arena of its state, and none has the one of `f`.
    Arena::resume(ArenaId::default(), microtasks::run);
    let outside = OUTSIDE.take().expect("the running turn");
    // Before the base: a signal between the two must not find the start of one stack with the end of another.
    stack::replace_lowest(outside.lowest);
    // SAFETY: the code that comes next is that of `outside`.
    unsafe { outside.context.make_current() };
    OWNER.set(outside.owner);
    CONTEXT.set(number);
    // Nothing of the turn uses its arenas any more.
    drop(outside.pins);
    result
}

/// Parks the running turn: `leave` goes to the code outside and comes back when the turn has the core again. Does
/// nothing outside a turn, or when the core has no place for another parked one.
pub(crate) fn park(leave: impl FnOnce()) {
    if PARKED.with_borrow(Vec::len) >= MAX_PARKED {
        return;
    }
    let Some(outside) = OUTSIDE.take() else { return };
    let owner = OWNER.replace(outside.owner);
    // The stack of the turn keeps the state alive.
    let running = RUNNING.replace(std::ptr::null_mut());
    let number = CONTEXT.replace(0);
    let parked = Parked { owner, queue: microtasks::take_of(owner), waiting: Vec::new() };
    PARKED.with_borrow_mut(|all| all.push(parked));
    let lowest = stack::replace_lowest(outside.lowest);
    // SAFETY: `leave` goes back to what started the turn or gave it the core, and this function to the turn.
    let (context, pins) = unsafe { rt_gc::park(outside.context, leave) };
    let outside = Outside { context, lowest: stack::replace_lowest(lowest), owner: OWNER.replace(owner), pins };
    OUTSIDE.set(Some(outside));
    RUNNING.set(running);
    CONTEXT.set(number);
    let turn = PARKED.with_borrow_mut(|all| {
        let at = all.iter().position(|turn| turn.owner == owner).expect("the turn is parked");
        all.swap_remove(at)
    });
    microtasks::put_back(turn.queue);
    turn.waiting.into_iter().for_each(Waker::wake);
}

/// Calls `f` with the queue of the parked turn of `owner`, when there is one.
pub(crate) fn with_parked_queue<R>(owner: Owner, f: impl FnOnce(&mut Queue) -> R) -> Option<R> {
    PARKED.with_borrow_mut(|parked| Some(f(&mut parked.iter_mut().find(|turn| turn.owner == owner)?.queue)))
}

/// Calls `f` with the queue of each parked turn.
pub(crate) fn each_parked_queue(mut f: impl FnMut(&Queue)) {
    PARKED.with_borrow(|parked| parked.iter().for_each(|turn| f(&turn.queue)));
}
