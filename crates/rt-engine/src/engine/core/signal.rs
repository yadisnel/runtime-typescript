//! POSIX signal handling for the per-core reactor.
//!
//! Signals are delivered to the process, but the reactor turns each one into a task on the
//! shard that registered it: the kernel-level handler only records the signal, and the
//! reactor runs the registered [`NoncopyableFunction`] from its poll loop, so handlers run as
//! ordinary reactor tasks and may use any shard-local state.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::engine::core::future::ExceptionPtr;
use crate::engine::core::posix::throw_system_error_on;
use crate::engine::core::reactor::{
    SA_RESTART, SA_SIGINFO, Sigaction, Signals, engine, engine_is_ready, pthread_kill,
    pthread_self, sigaction,
};
use crate::engine::core::reactor_backend::{SiginfoT, errno, set_errno};
use crate::engine::core::shard_id::this_shard_id;
use crate::engine::core::smp::Smp;
use crate::engine::util::interrupted::{Interrupted, in_handler};
use crate::engine::util::noncopyable_function::NoncopyableFunction;

/// Installs `handler` for signal `signo` on the calling shard's reactor.
///
/// * `signo` - the signal number (for example `SIGHUP`).
/// * `handler` - called from the reactor poll loop each time the signal arrives.
/// * `once` - when `true` the handler is removed after its first invocation.
///
/// Must be called on a reactor thread.
///
/// # Errors
///
/// Returns the error raised while installing the kernel-level handler (for example an
/// invalid signal number).
pub fn handle_signal(
    signo: i32,
    handler: NoncopyableFunction<fn()>,
    once: bool,
) -> Result<(), ExceptionPtr> {
    // SAFETY: on this shard's reactor thread; the signal table is reached for this call only
    // (registering a handler runs none).
    let signals = unsafe { &mut *std::ptr::addr_of_mut!((*engine())._signals) };
    if once {
        signals.handle_signal_once(signo, handler)
    } else {
        signals.handle_signal(signo, handler)
    }
}

/// The code of a signal that `tgkill` sent, which is how a thread sends one to another.
const SI_TKILL: i32 = -6;

/// What [`handle_signal_on_every_shard`] set.
struct Interruption {
    /// Runs in the signal handler of each shard.
    at_once: fn(),
    /// The thread of each shard, or 0 while it does not take the signal.
    threads: Box<[AtomicUsize]>,
}

static INTERRUPTION: OnceLock<Interruption> = OnceLock::new();

/// Makes every shard take each arrival of the signal `signo`, whatever it is doing: `at_once` interrupts the thread of
/// the shard, and `handler` runs later from its poll loop, as with [`handle_signal`]. Each shard calls it with the same
/// arguments, and [`stop_handling_on_this_shard`] before its thread ends. A process has one such signal.
///
/// `at_once` runs in a signal handler: it may only do what one can.
///
/// # Errors
///
/// As [`handle_signal`].
pub fn handle_signal_on_every_shard(
    signo: i32,
    at_once: fn(),
    handler: fn(),
) -> Result<(), ExceptionPtr> {
    let interruption = INTERRUPTION.get_or_init(|| Interruption {
        at_once,
        threads: (0..Smp::count()).map(|_| AtomicUsize::new(0)).collect(),
    });
    handle_signal(signo, NoncopyableFunction::<fn()>::new(handler), false)?;
    // SAFETY: gives the handle of this thread.
    let this = unsafe { pthread_self() };
    interruption.threads[this_shard_id() as usize].store(this, Ordering::SeqCst);
    let action = Sigaction {
        sa_sigaction: interrupted as *const () as usize,
        sa_mask: crate::engine::core::posix::make_empty_sigset_mask(),
        sa_flags: SA_SIGINFO | SA_RESTART,
        ..Sigaction::default()
    };
    // SAFETY: `action` is a valid sigaction, in place of the one of `handle_signal`.
    let r = unsafe { sigaction(signo, &action, std::ptr::null_mut()) };
    throw_system_error_on(r == -1, "sigaction")
}

/// Ends [`handle_signal_on_every_shard`] on this shard.
pub fn stop_handling_on_this_shard() {
    if let Some(interruption) = INTERRUPTION.get() {
        interruption.threads[this_shard_id() as usize].store(0, Ordering::SeqCst);
    }
}

/// The kernel gives a signal of the process to one of its threads, which sends it to the thread of each other shard.
extern "C" fn interrupted(signo: i32, info: *mut SiginfoT, context: *mut std::ffi::c_void) {
    let Some(interruption) = INTERRUPTION.get() else { return };
    let error = errno();
    // SAFETY: gives the handle of this thread.
    let this = unsafe { pthread_self() };
    // SAFETY: the kernel gives the handler a valid `info`.
    let is_of_this_thread = unsafe { (*info).si_code } == SI_TKILL;
    let mut is_shard = false;
    for thread in &interruption.threads {
        let thread = thread.load(Ordering::SeqCst);
        is_shard |= thread == this;
        if !is_of_this_thread && thread != 0 && thread != this {
            // SAFETY: a thread that has not called `stop_handling_on_this_shard`, so it runs.
            unsafe { pthread_kill(thread, signo) };
        }
    }
    if is_shard && engine_is_ready() {
        // SAFETY: the kernel gives the handler a valid `context`.
        let at = unsafe { Interrupted::read(context) };
        in_handler(at, interruption.at_once);
        Signals::action(signo, info, context);
    }
    set_errno(error);
}
