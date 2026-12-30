//! Promises (FR-009): the state, the continuations in the order they were registered, the reason of a rejection and
//! the value, unboxed. What waits on a promise runs in later microtasks, in the order it was registered (009 FR-005).

use std::ffi::c_void;
use std::ptr::NonNull;

use rt_gc::generations::{ArenaStore, write_barrier, write_barrier_ambiguous};
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, kind};
use rt_gc::type_info::AMBIGUOUS;
use rt_gc::{Arena, ArenaId, Heap, OutOfMemory, TypeInfo};

use crate::alloc::{allocate, region_beside};
use crate::microtasks::{self, Microtask};
use crate::rejection;
use crate::turns::Owner;

/// The offset of the value in a promise.
pub const VALUE_OFFSET: usize = size_of::<Promise>();

/// The state of a promise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PromiseState {
    /// Neither resolved nor rejected.
    Pending = 0,
    /// Resolved with the value.
    Fulfilled = 1,
    /// Rejected with the reason.
    Rejected = 2,
}

/// Flag: something awaited the promise, so a rejection has a handler.
pub const FLAG_HANDLED: u32 = 1;

/// Flag: the promise stands for an object of the program with a `then`. While it is pending, its `reason` is the list of
/// what follows it.
pub const FLAG_ADOPTED: u32 = 2;

/// The start of a promise; the value of type `T` follows it.
#[derive(Debug)]
#[repr(C)]
pub struct Promise {
    /// The header, with the type id of `promise <T>`.
    pub header: Header,
    /// The state.
    pub state: PromiseState,
    /// [`FLAG_HANDLED`] and [`FLAG_ADOPTED`].
    pub flags: u32,
    /// The last continuation registered, which links to the one before; null when there is none.
    pub continuations: *mut Continuation,
    /// The error of a rejection, or the list of a pending promise with [`FLAG_ADOPTED`]; null otherwise.
    pub reason: *mut u8,
}

/// A state machine waiting on a promise.
#[derive(Debug)]
#[repr(C)]
pub struct Continuation {
    /// The header, of kind [`CONTINUATION`](rt_gc::object::kind::CONTINUATION).
    pub header: Header,
    /// The function that resumes the state machine.
    pub resume: extern "C-unwind" fn(*mut u8),
    /// The state struct it takes, or null when it is in `arena_state`.
    pub state: *mut u8,
    /// The continuation registered before this one, or null.
    pub previous: *mut Self,
    /// The arena of the state, where the state machine goes on.
    pub arena: ArenaId,
    /// The state struct of a continuation of the heap when it is in an arena, which may end before the promise is
    /// settled. Then nothing goes on.
    pub arena_state: *mut u8,
    /// The request whose code waits, for the microtask that goes on.
    pub owner: Owner,
    /// The number that the program gave that code.
    pub context: i64,
    /// The return address of the call with which an `async` function waits, for the stacks of errors, and then the state
    /// struct is a [`Waiting`]; 0 for the functions of the runtime.
    pub place: usize,
}

/// The start of the state struct of an `async` function (009 FR-004).
#[derive(Debug)]
#[repr(C)]
pub struct Waiting {
    /// The header.
    pub header: Header,
    /// The number of the point it goes on from.
    pub point: i32,
    /// The promise of the function.
    pub promise: *mut Promise,
}

/// A pending promise of `type_id`, a registered type.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
pub fn new_promise(type_id: u32, region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    // All zeros: pending, without continuations nor reason.
    allocate(type_id, TypeInfo::of(type_id).size as usize, region)
}

/// Runs the barrier of every pointer of `value`, about to be the value of `promise`.
///
/// # Safety
///
/// `promise` is a live promise whose type has the pointers `offsets`, and `value` points to a value of its type.
unsafe fn check_value(promise: NonNull<u8>, offsets: &[u32], value: *const u8) -> Result<(), ArenaStore> {
    for offset in offsets {
        let at = (offset & !AMBIGUOUS) as usize;
        let Some(inside) = at.checked_sub(VALUE_OFFSET) else { continue };
        let field = promise.as_ptr().wrapping_add(at);
        // SAFETY: the caller's contract: a pointer-sized field is there in both. The value may be anywhere, so nothing
        // is assumed about its alignment.
        unsafe {
            let pointer = value.add(inside).cast::<*mut u8>().read_unaligned();
            if offset & AMBIGUOUS == 0 {
                write_barrier(promise, field, pointer)?;
            } else {
                write_barrier_ambiguous(promise, field, pointer.addr())?;
            }
        }
    }
    Ok(())
}

/// Fulfills a pending promise with the value at `value`; one that is settled stays as it is.
///
/// # Errors
///
/// [`ArenaStore`] when the promise is in the heap and the value points into an arena.
///
/// # Safety
///
/// `promise` is a live promise and `value` points to a value of its type, or is anything when the type has none.
pub unsafe fn resolve(promise: NonNull<u8>, value: *const u8) -> Result<(), ArenaStore> {
    let object = promise.cast::<Promise>().as_ptr();
    // SAFETY: the caller's contract; the size of the type is that of the promise with its value.
    unsafe {
        if (*object).state != PromiseState::Pending {
            return Ok(());
        }
        let info = TypeInfo::of(header(promise).type_id());
        let size = info.size as usize - VALUE_OFFSET;
        if size > 0 {
            check_value(promise, info.pointer_offsets, value)?;
            promise.add(VALUE_OFFSET).copy_from_nonoverlapping(NonNull::new_unchecked(value.cast_mut()), size);
        }
        (*object).reason = std::ptr::null_mut();
        settle(object, PromiseState::Fulfilled);
    }
    Ok(())
}

/// Rejects a pending promise with `reason`; one that is settled stays as it is.
///
/// # Errors
///
/// [`ArenaStore`] when the promise is in the heap and the error in an arena.
///
/// # Safety
///
/// `promise` is a live promise and `reason` a live error.
pub unsafe fn reject(promise: NonNull<u8>, reason: *mut u8) -> Result<(), ArenaStore> {
    let object = promise.cast::<Promise>().as_ptr();
    // SAFETY: the caller's contract.
    unsafe {
        if (*object).state != PromiseState::Pending {
            return Ok(());
        }
        write_barrier(promise, (&raw const (*object).reason).cast(), reason)?;
        (*object).reason = reason;
        settle(object, PromiseState::Rejected);
        if (*object).flags & FLAG_HANDLED == 0 {
            rejection::add(promise);
        }
    }
    Ok(())
}

/// Makes a pending promise stand for an object with a `then`: `followers` is the list of what follows it.
///
/// # Errors
///
/// [`ArenaStore`] when the promise is in the heap and the list in an arena.
///
/// # Safety
///
/// `promise` is a live promise that is pending, and `followers` a live object.
pub unsafe fn adopt(promise: NonNull<u8>, followers: *mut u8) -> Result<(), ArenaStore> {
    let object = promise.cast::<Promise>().as_ptr();
    // SAFETY: the caller's contract.
    unsafe {
        write_barrier(promise, (&raw const (*object).reason).cast(), followers)?;
        (*object).reason = followers;
        (*object).flags |= FLAG_ADOPTED;
    }
    Ok(())
}

/// The list given to [`adopt`], for something that will follow the promise and so handles its rejection; null when the
/// promise is settled or stands for no object.
///
/// # Safety
///
/// `promise` is a live promise.
#[must_use]
pub unsafe fn followers(promise: NonNull<u8>) -> *mut u8 {
    let object = promise.cast::<Promise>().as_ptr();
    // SAFETY: the caller's contract.
    unsafe {
        if (*object).flags & FLAG_ADOPTED == 0 {
            return std::ptr::null_mut();
        }
        (*object).flags |= FLAG_HANDLED;
        (*object).reason
    }
}

/// Ends a pending promise: a microtask for each continuation, the first registered first.
///
/// # Safety
///
/// `promise` is a live promise.
unsafe fn settle(promise: *mut Promise, state: PromiseState) {
    // SAFETY: the caller's contract. The continuations are live: the promise points to the last one, and each one to
    // the one before; nothing here allocates in the heap. A state in an arena is only passed on.
    unsafe {
        (*promise).state = state;
        (*promise).flags &= !FLAG_ADOPTED;
        let mut next = std::mem::replace(&mut (*promise).continuations, std::ptr::null_mut());
        let mut waiting = Vec::new();
        while let Some(continuation) = next.as_ref() {
            let Continuation { resume, state, arena, arena_state, owner, context, place, .. } = *continuation;
            let env = if arena_state.is_null() { state } else { arena_state };
            waiting.push(Microtask { f: resume, env, arena, owner, context, is_state: place != 0 });
            next = continuation.previous;
        }
        waiting.into_iter().rev().for_each(microtasks::add);
    }
}

/// Runs `resume` with `state` in a microtask once `promise` is settled, in the arena of the state, or without one
/// when the state is in the heap. When the arena of the state ends before, nothing runs.
///
/// # Errors
///
/// [`OutOfMemory`] when there is no room for the continuation.
///
/// # Panics
///
/// Never: a state in an arena is not stored in the heap.
///
/// # Safety
///
/// `promise` is a live promise, and `state` a live object or null, which is a [`Waiting`] when `place` is not 0.
pub unsafe fn wait(
    state: *mut u8,
    promise: NonNull<u8>,
    resume: extern "C-unwind" fn(*mut u8),
    place: usize,
) -> Result<(), OutOfMemory> {
    let object = promise.cast::<Promise>().as_ptr();
    // SAFETY: the caller's contract. The handle keeps the state alive while the continuation is made; the caller's frame
    // keeps the promise.
    unsafe {
        (*object).flags |= FLAG_HANDLED;
        if (*object).state != PromiseState::Pending {
            microtasks::go_on(resume, state, place != 0);
            return Ok(());
        }
        let _alive = NonNull::new(state).map(Heap::root);
        let _promise = Heap::root(promise);
        let region = region_beside(promise);
        let made = allocate(kind::CONTINUATION, size_of::<Continuation>(), region)?;
        let continuation = made.cast::<Continuation>().as_ptr();
        let stores = "a continuation beside its promise";
        write_barrier(promise, (&raw const (*object).continuations).cast(), made.as_ptr()).expect(stores);
        let arena = Arena::id_of(state);
        if region == Region::Heap && arena != ArenaId::default() {
            (*continuation).arena_state = state;
        } else {
            write_barrier(made, (&raw const (*continuation).state).cast(), state).expect(stores);
            (*continuation).state = state;
        }
        (*continuation).arena = arena;
        (*continuation).owner = Owner::current();
        (*continuation).context = crate::turns::context();
        (*continuation).resume = resume;
        (*continuation).place = place;
        (*continuation).previous = (*object).continuations;
        (*object).continuations = continuation;
    }
    Ok(())
}

/// Gives `visit` the places where the functions that wait for the one with the state `state` wait, the innermost first,
/// until it is false. It ends at a promise that nothing waits for, or several functions do: then none of them is the
/// caller.
///
/// # Safety
///
/// `state` is null or the live state struct of an `async` function.
pub(crate) unsafe fn callers(state: *const u8, mut visit: impl FnMut(usize) -> bool) {
    let mut state = state.cast::<c_void>().cast::<Waiting>();
    // SAFETY: the caller's contract. A live state has its live promise, whose continuations are live and have the state of
    // the function that waits; one in an arena is live while the arena is.
    while let Some(waiting) = unsafe { state.as_ref() } {
        // SAFETY: as above.
        let Some(next) = (unsafe { waiting.promise.as_ref().and_then(|promise| promise.continuations.as_ref()) })
        else {
            return;
        };
        let is_alive = next.arena == ArenaId::default() || Arena::is_in_use(next.arena);
        if !next.previous.is_null() || next.place == 0 || !is_alive || !visit(next.place) {
            return;
        }
        state = if next.arena_state.is_null() { next.state } else { next.arena_state }.cast();
    }
}
