//! Starting the engine on the planned cores and running the program's `main` on each one.

use std::fmt;
use std::future::Future as StdFuture;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, LazyLock};

use rt_engine::engine::core::app_template::{AppTemplate, Config};
use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::future::ExceptionPtr;
use rt_engine::engine::core::memory::engine_allocator_in_use;
use rt_engine::engine::core::metrics::{Description, make_gauge};
use rt_engine::engine::core::metrics_registration::MetricGroups;
use rt_engine::engine::core::posix::{exit_immediately, get_current_cpuset, set_this_thread_name};
use rt_engine::engine::core::reactor::{engine_is_ready, later};
use rt_engine::engine::core::reactor_backend::ReactorBackendSelector;
use rt_engine::engine::core::resource::get_machine_memory_from_sysconf;
use rt_engine::engine::core::shard_id::this_shard_id;
use rt_engine::engine::core::smp::Smp;
use rt_engine::engine::net::fd_passing::take_activated_fds;
use rt_engine::engine::util::log::Logger;
use rt_engine::log_info;
use std::os::fd::OwnedFd;

use crate::backend::{Probe, parse_kernel_release};
use crate::cores::Machine;
use crate::handover::Entry;
use crate::{Backend, Builder, Environment, Runtime, StartError};
use crate::{activation, inherit};

/// The metric group of the runtime: its metrics are named `rt_<name>`.
const METRIC_GROUP: &str = "rt";

/// The exit code of a program that runs the runtime without the engine's allocator (`EX_SOFTWARE`).
const NO_ENGINE_ALLOCATOR_EXIT_CODE: i32 = 70;

/// The exit code of a process whose blocking pool could not start (`EX_OSERR` of `sysexits.h`).
const BLOCKING_POOL_EXIT_CODE: i32 = 71;
/// The exit code of a process whose core panicked, as Rust's own for a panic on the main thread.
const PANIC_EXIT_CODE: i32 = 101;

/// The CPU each core of the running runtime is pinned to (`None` with pinning off), set once by [`Runtime::run`].
static CORE_CPUS: std::sync::OnceLock<Vec<Option<u32>>> = std::sync::OnceLock::new();

/// The CPU of each core of the running runtime; empty before it runs.
pub(crate) fn core_cpus() -> &'static [Option<u32>] {
    CORE_CPUS.get().map_or(&[], Vec::as_slice)
}

/// What a program that listens logs about its reactor backend, set once by [`Runtime::run`].
static BACKEND_LINE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// Logs the reactor backend when it is not the usual one. Only the first call of the process does something.
pub(crate) fn tell_backend() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        if let Some(line) = BACKEND_LINE.get().and_then(Option::as_ref) {
            log_info!(LOG, "{}", line);
        }
    });
}

/// The runtime's logger, named `rt`.
pub(crate) static LOG: LazyLock<Pin<Box<Logger>>> =
    LazyLock::new(|| Logger::new(rt_names::PRODUCT).expect("the logger `rt` is registered once, here"));

/// A core of the running runtime, numbered from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreId(pub u32);

impl fmt::Display for CoreId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "core {}", self.0)
    }
}

/// The current core.
///
/// # Panics
///
/// Outside a core thread of a running runtime.
#[must_use]
pub fn core_id() -> CoreId {
    assert!(engine_is_ready(), "core_id() is called outside a core thread");
    CoreId(this_shard_id())
}

/// The number of cores of the running runtime.
#[must_use]
pub fn core_count() -> u32 {
    Smp::count()
}

/// The text of a panic's payload.
fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let text = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with a payload that is not text".to_owned());
    match info.location() {
        Some(at) => format!("{text} (at {}:{})", at.file(), at.line()),
        None => text,
    }
}

/// Installs, once per process, the hook that turns a panic on a core into the end of the process: it
/// prints `core N panicked: <message>`, the stack and the calls of compiled code in it, then exits with code 101 at once, so the process never goes on
/// with fewer cores serving. A panic on another thread goes to the hook installed before.
fn install_panic_hook() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !engine_is_ready() {
                previous(info);
                return;
            }
            crate::log::flush();
            let backtrace = std::backtrace::Backtrace::force_capture();
            eprintln!("core {} panicked: {}\nstack backtrace:\n{backtrace}", this_shard_id(), panic_message(info));
            let calls = rt_abi::backtrace::here();
            if !calls.is_empty() {
                eprintln!("calls of the program:{calls}");
            }
            exit_immediately(PANIC_EXIT_CODE);
        }));
    });
}

/// Takes the listening sockets of socket activation, if the variables name this process, and keeps them by name for
/// `listen`.
fn take_activated_sockets() -> Result<(), StartError> {
    let var = |name: &str| std::env::var(name).ok();
    let names = activation::names(
        std::process::id(),
        var("LISTEN_PID").as_deref(),
        var("LISTEN_FDS").as_deref(),
        var("LISTEN_FDNAMES").as_deref(),
    )
    .map_err(|e| StartError::Activation(e.to_string()))?;
    if names.is_empty() {
        return Ok(());
    }
    let fds = take_activated_fds(names.len()).map_err(|e| StartError::Activation(e.to_string()))?;
    let mut descriptors = Vec::with_capacity(fds.len());
    for (name, fd) in names.into_iter().zip(fds) {
        let socket = std::net::TcpListener::from(fd);
        let address = socket.local_addr().map_err(|e| StartError::Activation(format!("descriptor `{name}`: {e}")))?;
        descriptors.push((Entry { name, address }, OwnedFd::from(socket)));
    }
    inherit::offer(descriptors);
    Ok(())
}

impl Builder {
    /// Takes the sockets of socket activation, reads the machine (the affinity mask of the calling thread, the cgroup
    /// limits, the memory, the NUMA nodes) and `RT_CORES`, and plans the runtime.
    ///
    /// # Errors
    ///
    /// [`StartError::NoCpus`] for an empty mask, [`StartError::Memory`] when the memory per core does not fit, and
    /// [`StartError::Environment`] for an invalid `RT_CORES` or a file of the machine that cannot be read, and
    /// [`StartError::Activation`] for socket activation variables or descriptors that cannot be used.
    pub fn build(self) -> Result<Runtime, StartError> {
        take_activated_sockets()?;
        rt_abi::trace::set_full(std::env::var(rt_names::env_var("BACKTRACE")).is_ok_and(|value| value == "full"));
        let machine =
            Machine::read(Path::new("/"), get_current_cpuset().into_iter().collect(), get_machine_memory_from_sysconf)?;
        let environment = Environment {
            rt_cores: std::env::var(rt_names::env_var("CORES")).ok(),
            rt_reactor: std::env::var(rt_names::env_var("REACTOR")).ok(),
            probe: probe(),
        };
        self.build_on(&machine, &environment)
    }
}

/// What this machine's kernel has.
#[must_use]
pub fn probe() -> Probe {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let io_uring = ReactorBackendSelector::available()
        .is_ok_and(|all| all.iter().any(|b| b.name().as_str() == Backend::IoUring.name()));
    Probe { kernel: parse_kernel_release(&release), io_uring }
}

/// Names a core thread `rt-core-N`. Core 0 is the process's main thread and keeps the program's name, which
/// `ps` and `pidof` show.
fn name_core_thread(core: CoreId) {
    if core.0 != 0
        && let Err(e) = set_this_thread_name(&format!("rt-core-{}", core.0))
    {
        log_info!(LOG, "{} keeps its engine thread name: {}", core, e);
    }
}

/// Registers the metric `rt_core_pinned` of the current core; the groups keep it while they live.
fn register_pinned_metric(is_pinned: bool) -> (MetricGroups, Result<(), ExceptionPtr>) {
    let mut metrics = MetricGroups::default();
    let registered = metrics
        .add_group(
            METRIC_GROUP,
            vec![make_gauge(
                "core_pinned",
                move || i64::from(is_pinned),
                Description::new("Whether the core is pinned to its CPU (1) or not (0)"),
                vec![],
            )],
        )
        .map(|_| ());
    (metrics, registered)
}

impl Runtime {
    /// Checks the allocator, installs the panic hook and starts the blocking pool; the error is the exit code.
    fn prepare(&self) -> Result<(), i32> {
        if !engine_allocator_in_use() {
            eprintln!(
                "rt: the runtime needs the engine's allocator: invoke rt_runtime::use_engine_allocator!() at the root \
                 of the program"
            );
            return Err(NO_ENGINE_ALLOCATOR_EXIT_CODE);
        }
        install_panic_hook();
        rt_engine::engine::util::backtrace::set_frame_note(rt_abi::backtrace::note);
        rt_engine::engine::util::backtrace::set_fault_note(rt_abi::stack::explain_fault);
        rt_engine::engine::util::interrupted::set_caller_walk(rt_abi::stack::interrupted_calls);
        crate::hooks::freeze();
        crate::memory::set_limit(self.plan.memory_per_core);
        // Started from the calling thread before the engine pins it, so the pool threads keep the process's CPUs.
        if let Err(e) = crate::blocking::start(self.blocking_threads, self.blocking_queue) {
            eprintln!("rt: the blocking pool could not start: {e}");
            return Err(BLOCKING_POOL_EXIT_CODE);
        }
        Ok(())
    }

    /// Starts one engine thread per core, runs `main` on each, and returns the exit code: 0 when every core returns 0,
    /// otherwise the first non-zero code, or the engine's own code when it fails to start. A program that did not
    /// install the engine's allocator with [`use_engine_allocator!`](crate::use_engine_allocator) gets code 70 and a
    /// message, and no core starts: the engine needs its allocator for every allocation of the cores.
    pub fn run<F, Fut>(self, main: F) -> i32
    where
        F: Fn(CoreId) -> Fut + Send + Sync + 'static,
        Fut: StdFuture<Output = i32> + 'static,
    {
        if let Err(code) = self.prepare() {
            return code;
        }
        let _ = CORE_CPUS.set(self.plan.cpus.clone());
        let _ = BACKEND_LINE.set(self.backend.line());
        let program = crate::start::arguments().first();
        let program = program.map_or_else(|| rt_names::PRODUCT.to_owned(), |name| name.to_string_lossy().into_owned());
        let args = self.engine_args(&program);
        // The engine refuses a level for a logger that nobody has made yet.
        LazyLock::force(&LOG);
        let pinned: Arc<Vec<bool>> = Arc::new((0..self.plan.cores).map(|core| self.plan.pinned(core)).collect());
        let main = Arc::new(main);
        let exit_code = Arc::new(AtomicI32::new(0));
        // The runtime's own handlers replace the engine's, which stop the reactor at once.
        let mut app = AppTemplate::new(Config { auto_handle_sigint_sigterm: false, ..Config::default() });
        // The runtime's settings come from the builder and the environment, never from the engine's files.
        app.set_configuration_reader(Box::new(|_| Ok(())));
        let first_code = Arc::clone(&exit_code);
        let engine_code = app.run(args, move || {
            // Once, on core 0, before the program runs.
            if let Err(e) = crate::signals::install() {
                log_info!(LOG, "the signal handlers could not be installed: {:?}", e);
            }
            let (main, exit_code, pinned) = (Arc::clone(&main), Arc::clone(&first_code), Arc::clone(&pinned));
            Smp::invoke_on_all(move || {
                let core = CoreId(this_shard_id());
                name_core_thread(core);
                crate::hooks::core_started(core);
                if let Err(e) = crate::sigquit::install() {
                    log_info!(LOG, "{} does not take SIGQUIT: {:?}", core, e);
                }
                let is_pinned = pinned.get(core.0 as usize).copied().unwrap_or(false);
                let (metrics, registered) = register_pinned_metric(is_pinned);
                let running = main(core);
                make_coroutine(async move {
                    registered?;
                    // `main` starts in a run of tasks of its own, which the stall detector watches: polled here,
                    // inside the start of the engine, a long first step would go unreported.
                    later().await?;
                    let result = running.await;
                    crate::hooks::core_stopped(core);
                    crate::sigquit::remove();
                    if result != 0 {
                        let _ = exit_code.compare_exchange(0, result, Ordering::SeqCst, Ordering::SeqCst);
                    }
                    drop(metrics);
                    Ok(())
                })
            })
        });
        if engine_code != 0 { engine_code } else { exit_code.load(Ordering::SeqCst) }
    }
}
