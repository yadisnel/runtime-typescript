//! Signals (002 FR-016). The first `SIGTERM` or `SIGINT` starts a graceful shutdown on every core: after the delay that
//! the project sets, the listeners stop accepting, so the program's accept loops end, and the hooks of [`on_shutdown`] run. A second one ends the process at
//! once with code 130. `SIGHUP` runs the hooks of [`on_reload`] on every core. `SIGPIPE` is ignored, as the standard
//! library already sets for Rust programs: a write to a closed peer fails with `EPIPE`.

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use rt_engine::engine::core::posix::exit_immediately;
use rt_engine::engine::core::reactor::{SIGINT, SIGTERM};
use rt_engine::engine::core::signal::handle_signal;
use rt_engine::engine::core::sleep::sleep_steady;
use rt_engine::engine::core::smp::Smp;
use rt_engine::engine::util::noncopyable_function::NoncopyableFunction;

use crate::app::{self, Phase};
use crate::systemd;

/// `SIGHUP` of `<signal.h>`.
const SIGHUP: i32 = 1;
/// The exit code of a process ended by a second shutdown signal (128 + `SIGINT`).
const SECOND_SIGNAL_EXIT_CODE: i32 = 130;

static SHUTDOWN_HOOKS: Mutex<Vec<fn()>> = Mutex::new(Vec::new());
static RELOAD_HOOKS: Mutex<Vec<fn()>> = Mutex::new(Vec::new());
static DELAY: OnceLock<Duration> = OnceLock::new();
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

/// Ends the process at once with `code`, after what the standard output still holds is written.
pub fn exit(code: i32) -> ! {
    // A closed output loses it.
    let _ = std::io::stdout().flush();
    crate::log::flush();
    exit_immediately(code)
}

/// Registers `hook`, run on every core by the first `SIGTERM` or `SIGINT`.
pub fn on_shutdown(hook: fn()) {
    SHUTDOWN_HOOKS.lock().unwrap_or_else(PoisonError::into_inner).push(hook);
}

/// Registers `hook`, run on every core by `SIGHUP`.
pub fn on_reload(hook: fn()) {
    RELOAD_HOOKS.lock().unwrap_or_else(PoisonError::into_inner).push(hook);
}

/// Whether a signal has started the graceful shutdown.
#[must_use]
pub fn is_shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::SeqCst)
}

/// Runs the hooks of `hooks` on every core.
fn run_on_every_core(hooks: &'static Mutex<Vec<fn()>>) {
    let hooks: Vec<fn()> = hooks.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let _ = Smp::invoke_on_all(move || {
        for hook in &hooks {
            hook();
        }
    });
}

/// The handler of `SIGTERM` and `SIGINT`: a graceful shutdown the first time, the end of the process the second.
fn shut_down() {
    if SHUTTING_DOWN.swap(true, Ordering::SeqCst) {
        exit_immediately(SECOND_SIGNAL_EXIT_CODE);
    }
    let was_ready = app::is_ready();
    if app::advance(Phase::Draining) {
        systemd::notify(systemd::STOPPING);
        app::wake_all();
    }
    let delay = DELAY.get().copied().filter(|_| was_ready).unwrap_or_default();
    if delay.is_zero() {
        return stop_serving();
    }
    // The balancers see that the process ends before it takes no more connections.
    crate::spawn(async move {
        let _ = sleep_steady(delay).await;
        stop_serving();
    });
}

fn stop_serving() {
    let _ = Smp::invoke_on_all(crate::listen::stop_accepting_on_this_core);
    run_on_every_core(&SHUTDOWN_HOOKS);
}

/// Sets how long a process that is ready goes on taking connections after the signal (054 FR-004).
pub(crate) fn set_delay(delay: Duration) {
    let _ = DELAY.set(delay);
}

/// Starts a graceful shutdown as the first `SIGTERM` does, from any thread; nothing when one is under way.
pub fn begin_shutdown() {
    rt_engine::engine::core::alien::run_on_shard(0, || {
        if !SHUTTING_DOWN.load(Ordering::SeqCst) {
            shut_down();
        }
    });
}

/// Installs the handlers on the current core (core 0, once the engine runs).
///
/// # Errors
///
/// The engine's error of installing a handler.
pub(crate) fn install() -> Result<(), rt_engine::engine::core::future::ExceptionPtr> {
    handle_signal(SIGTERM, NoncopyableFunction::<fn()>::new(shut_down), false)?;
    handle_signal(SIGINT, NoncopyableFunction::<fn()>::new(shut_down), false)?;
    handle_signal(SIGHUP, NoncopyableFunction::<fn()>::new(|| run_on_every_core(&RELOAD_HOOKS)), false)
}
