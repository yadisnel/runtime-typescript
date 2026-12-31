//! The memory of compiled code on each core: [`use_collector`] ties the heap and the arenas
//! of `rt-gc` and the state of `rt-abi` to the hooks of the runtime.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rt_abi::rejection::Rejection;
use rt_abi::request_entry::Failure;
use rt_engine::engine::core::lowres_clock::LowresSystemClock;
use rt_engine::engine::core::posix::exit_immediately;
use rt_gc::{GcParams, Heap};

use crate::{CoreId, on_core_start, on_idle, on_task_end};

/// The bytes each core may use, from the plan of the runtime.
static LIMIT: OnceLock<usize> = OnceLock::new();

/// Keeps the memory per core for the start hooks; called once before the cores start.
pub(crate) fn set_limit(bytes: u64) {
    let _ = LIMIT.set(usize::try_from(bytes).unwrap_or(usize::MAX));
}

/// The parameters of the heaps, when the program sets any.
static PARAMS: OnceLock<GcParams> = OnceLock::new();

/// Keeps the parameters of the heaps for the start hooks; called once before the cores start.
#[cfg(target_os = "linux")]
pub(crate) fn set_params(params: GcParams) {
    let _ = PARAMS.set(params);
}

fn params() -> GcParams {
    PARAMS.get().copied().unwrap_or_default()
}

fn start(core: CoreId) {
    let params = params().with_env(|name| std::env::var(name).ok());
    Heap::init_core_with(core.0, LIMIT.get().copied().unwrap_or(usize::MAX), params);
    rt_abi::start_core();
    rt_abi::stack::use_thread_stack();
    crate::profile::enter(core);
}

/// What follows each task: the microtasks it queued and those they queue, before any other task runs.
fn task_ended() {
    end_task();
    Heap::run_finalizers();
    tell_the_dead();
}

/// Runs the microtasks and forgets what the task read of weak references. The synchronous code of a parked turn has not
/// ended, so that what it read stays alive.
fn end_task() {
    crate::turns::run_microtasks();
    if !rt_abi::turns::is_any_parked() {
        Heap::end_job();
    }
}

fn idle() -> bool {
    let has_more = Heap::idle_work(params().slice);
    tell_the_dead() || has_more
}

/// Calls the functions that wait for the death of an object the collections found dead, and gives whether
/// there was any.
fn tell_the_dead() -> bool {
    let is_any = rt_abi::weak_entry::notify() > 0;
    if is_any {
        end_task();
    }
    is_any
}

/// Whether a core is ending the process.
static IS_ENDING: AtomicBool = AtomicBool::new(false);

/// Writes why the process ends and ends it, without waiting for the other cores. They initialize the same modules, so
/// the same error may come from each of them at the same time: only the first one is written.
fn end(message: &str, code: i32) -> ! {
    if IS_ENDING.swap(true, Ordering::SeqCst) {
        loop {
            std::thread::park();
        }
    }
    crate::log::flush();
    eprintln!("{message}");
    exit_immediately(code)
}

const NANOS_PER_MILLISECOND: i64 = 1_000_000;

/// The milliseconds since the epoch, by the clock that the reactor of the core reads in each turn.
fn clock() -> i64 {
    LowresSystemClock::now().nanos_since_epoch().div_euclid(NANOS_PER_MILLISECOND)
}

/// The nanoseconds since the epoch, by the clock of the system. They fit until the year 2262.
fn now() -> i64 {
    let nanos = |time: std::time::Duration| i64::try_from(time.as_nanos()).unwrap_or(i64::MAX);
    SystemTime::now().duration_since(UNIX_EPOCH).map_or_else(|before| -nanos(before.duration()), nanos)
}

/// The nanoseconds since the first call, by a clock that never goes back and that all the cores share.
fn monotonic() -> i64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    i64::try_from(START.elapsed().as_nanos()).unwrap_or(i64::MAX)
}

/// Ends the request that a rejection that nothing handled belongs to, whose server logs it, or logs it when there is
/// none that waits for its reply. The core goes on.
fn unhandled(rejection: &Rejection) {
    let text = rejection.text();
    rt_abi::stray::tell(rejection.owner(), &text);
    if rt_abi::request_entry::end_of(rejection.owner(), Failure::of_program(text.clone())) {
        return;
    }
    let core = rt_gc::core_ctx::with(rt_gc::core_ctx::CoreContext::core_id);
    rt_abi::console_entry::complain(&format!(
        "error: core {core}: a promise was rejected and nothing handles it: {text}"
    ));
}

/// Gives every core what compiled code needs, from its start on: the heap and the arenas within the memory per core,
/// the state of `rt-abi`, the timers, the turns that yield, the microtasks and the finalizers at the end of each
/// task, and collection work while the core is idle. Called once, before [`Runtime::run`](crate::Runtime::run).
///
/// # Panics
///
/// When the runtime already runs, or the second time.
pub fn use_collector() {
    rt_abi::fail::set_end(end);
    rt_abi::date_entry::set_clock(clock);
    rt_abi::time_entry::set_clocks(rt_abi::time_entry::Clocks { now, monotonic });
    rt_abi::rejection::set_report(unhandled);
    rt_abi::preempt::set_yield(crate::turns::leave);
    rt_abi::debugger::set_traced(crate::debugger::is_attached);
    crate::timers::install();
    crate::jobs::install();
    crate::smp::install();
    crate::log::install();
    crate::native::install();
    crate::figures::install();
    on_core_start(start);
    on_task_end(task_ended);
    on_idle(idle);
}
