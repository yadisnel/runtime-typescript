//! The runtime of rt programs (002): it starts one engine thread per core and gives the standard library its cores,
//! listeners, handover, signals, blocking pool and hooks.
//!
//! [`Runtime::builder`] collects the settings, [`Builder::build`] reads the machine and plans the cores
//! ([`cores`]), and `Runtime::run` starts the engine with the options of [`Runtime::engine_args`] alone: neither the
//! program's arguments nor the engine's configuration files reach it.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

pub mod activation;
#[cfg(target_os = "linux")]
mod alarm;
pub mod app;
pub mod backend;
#[cfg(target_os = "linux")]
mod blocking;
#[cfg(target_os = "linux")]
pub mod calls;
pub mod cores;
#[cfg(target_os = "linux")]
mod figures;
pub mod handover;
#[cfg(target_os = "linux")]
mod handover_io;
#[cfg(target_os = "linux")]
mod hooks;
#[cfg(target_os = "linux")]
mod inherit;
#[cfg(target_os = "linux")]
pub mod inotify;
#[cfg(target_os = "linux")]
mod jobs;
#[cfg(target_os = "linux")]
mod listen;
#[cfg(target_os = "linux")]
pub mod log;
#[cfg(target_os = "linux")]
mod memory;
#[cfg(target_os = "linux")]
mod native;
#[cfg(target_os = "linux")]
pub mod profile;
pub mod requests;
#[cfg(target_os = "linux")]
mod run;
#[cfg(target_os = "linux")]
mod sendfile;
pub mod settings;
#[cfg(target_os = "linux")]
pub mod signals;
#[cfg(target_os = "linux")]
mod sigquit;
#[cfg(target_os = "linux")]
mod smp;
pub mod start;
pub mod steer;
#[cfg(target_os = "linux")]
mod submit;
pub mod systemd;
#[cfg(target_os = "linux")]
mod timers;
#[cfg(target_os = "linux")]
mod turns;

#[cfg(target_os = "linux")]
pub use alarm::Alarm;
#[cfg(target_os = "linux")]
pub use blocking::{BlockingError, spawn_blocking};
#[cfg(target_os = "linux")]
pub use handover_io::{HandoverServer, Taken, handover_listen, handover_receive, handover_take};
#[cfg(target_os = "linux")]
pub use hooks::{on_core_start, on_core_stop, on_idle, on_task_end, spawn};
#[cfg(target_os = "linux")]
pub use listen::{Listener, Reader, Stopper, TcpStream, Writer, connect_unix, listen};
#[cfg(target_os = "linux")]
pub use memory::use_collector;
/// Whether the current task has used its quota and should yield (002 FR-019); compiled code reads the same flag through
/// the C symbol `rt_need_preempt` (D-057).
#[cfg(target_os = "linux")]
pub use rt_engine::engine::core::preempt::need_preempt;
#[cfg(target_os = "linux")]
pub use run::{CoreId, core_count, core_id, probe};
#[cfg(target_os = "linux")]
pub use sendfile::sendfile;
#[cfg(target_os = "linux")]
pub use signals::exit;
#[cfg(target_os = "linux")]
pub use submit::submit_to;
#[cfg(target_os = "linux")]
pub use turns::{Owner, run_microtasks, turn};

/// Installs the engine's per-core allocator as the global allocator of an executable (002 FR-006).
/// Only the executables built by `rt build` invoke it; the compiler and the CLI keep the system
/// allocator.
pub use rt_engine::use_engine_allocator;

use backend::{BackendError, Choice, Probe};
use cores::{CoresError, Machine, Plan, Request};

/// The default time after which a task should yield (data model of 002).
const DEFAULT_TASK_QUOTA: Duration = Duration::from_micros(500);
/// The default backlog of a listening socket (data model of 002).
const DEFAULT_BACKLOG: u32 = 4096;

/// How the connections of a reuseport group reach the cores (002 FR-011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Steer {
    /// To the core whose CPU received the connection, with a classic BPF program on the group.
    #[default]
    Cpu,
    /// By the kernel's hash of the connection's addresses.
    Hash,
}

impl Steer {
    /// The name of the steering in `rt.toml`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Steer::Cpu => "cpu",
            Steer::Hash => "hash",
        }
    }
}

/// The options of [`listen`](crate::listen) (data model of 002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenOptions {
    /// The `listen` backlog.
    pub backlog: u32,
    /// How connections reach the cores.
    pub steer: Steer,
    /// The listener's name for a handover and `LISTEN_FDNAMES`; the address as text when `None`.
    pub name: Option<String>,
}

impl Default for ListenOptions {
    fn default() -> Self {
        ListenOptions { backlog: DEFAULT_BACKLOG, steer: Steer::default(), name: None }
    }
}

/// The default time a task may hold its core before the stall detector reports it (data model of 002).
const DEFAULT_STALL_THRESHOLD: Duration = Duration::from_millis(50);
/// The default length of each core's queue of blocking calls.
const DEFAULT_BLOCKING_QUEUE: u32 = 1024;
/// The smallest default number of blocking threads.
const MIN_BLOCKING_THREADS: u32 = 4;

/// A reactor backend of the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// `io_uring`, the default where the kernel allows it.
    IoUring,
    /// `epoll`, the fallback.
    Epoll,
    /// Linux AIO with `epoll`.
    LinuxAio,
}

impl Backend {
    /// Every backend, in the order the engine prefers them.
    pub const ALL: [Backend; 3] = [Backend::IoUring, Backend::Epoll, Backend::LinuxAio];

    /// The name of the backend in the engine's `--reactor-backend` option.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Backend::IoUring => "io_uring",
            Backend::Epoll => "epoll",
            Backend::LinuxAio => "linux-aio",
        }
    }
}

/// Why a runtime cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    /// The affinity mask has no CPU.
    NoCpus,
    /// The memory per core does not fit in the memory the process may use, or is zero.
    Memory {
        /// The memory per core, in bytes.
        per_core: u64,
        /// The number of cores.
        cores: u32,
        /// The memory the process may use, in bytes.
        available: u64,
    },
    /// The environment or the files of the machine are invalid: `RT_CORES`, a cgroup file, `/proc/meminfo`.
    Environment(CoresError),
    /// `RT_REACTOR` names no backend.
    Backend(BackendError),
    /// The variables or the descriptors of socket activation cannot be used.
    Activation(String),
}

impl From<CoresError> for StartError {
    fn from(error: CoresError) -> Self {
        match error {
            CoresError::NoCpus => StartError::NoCpus,
            CoresError::Memory { per_core, cores, available } => StartError::Memory { per_core, cores, available },
            other => StartError::Environment(other),
        }
    }
}

impl From<BackendError> for StartError {
    fn from(error: BackendError) -> Self {
        StartError::Backend(error)
    }
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the runtime cannot start: ")?;
        match self {
            StartError::NoCpus => write!(f, "{}", CoresError::NoCpus),
            StartError::Memory { per_core, cores, available } => {
                write!(f, "{}", CoresError::Memory { per_core: *per_core, cores: *cores, available: *available })
            }
            StartError::Environment(error) => write!(f, "{error}"),
            StartError::Backend(error) => write!(f, "{error}"),
            StartError::Activation(reason) => write!(f, "socket activation: {reason}"),
        }
    }
}

impl std::error::Error for StartError {}

/// The settings of a runtime before it reads the machine.
#[derive(Debug, Clone, Default)]
pub struct Builder {
    request: Request,
    backend: Option<Backend>,
    blocking_threads: Option<u32>,
    blocking_queue: Option<u32>,
    task_quota: Option<Duration>,
    stall_threshold: Option<Duration>,
    is_quiet: bool,
}

impl Builder {
    /// Sets the core count; `0` means the default. Values above the affinity mask are capped.
    #[must_use]
    pub fn cores(mut self, n: u32) -> Self {
        self.request.cores = n;
        self
    }

    /// Turns CPU pinning on or off.
    #[must_use]
    pub fn pin(mut self, on: bool) -> Self {
        self.request.pin = Some(on);
        self
    }

    /// Sets the memory each core's allocator may use, in bytes.
    #[must_use]
    pub fn memory_per_core(mut self, bytes: u64) -> Self {
        self.request.memory_per_core = Some(bytes);
        self
    }

    /// Forces a reactor backend.
    #[must_use]
    pub fn reactor_backend(mut self, backend: Backend) -> Self {
        self.backend = Some(backend);
        self
    }

    /// Sizes the blocking pool: its threads and the queue of each core.
    #[must_use]
    pub fn blocking(mut self, threads: u32, queue_per_core: u32) -> Self {
        self.blocking_threads = Some(threads);
        self.blocking_queue = Some(queue_per_core);
        self
    }

    /// Sets the time after which a task should yield.
    #[must_use]
    pub fn task_quota(mut self, quota: Duration) -> Self {
        self.task_quota = Some(quota);
        self
    }

    /// Sets the time a task may hold its core before the stall detector logs its stack (002 FR-023).
    #[must_use]
    pub fn stall_threshold(mut self, threshold: Duration) -> Self {
        self.stall_threshold = Some(threshold);
        self
    }

    /// Logs only warnings and errors of the runtime: a program that checks its configuration has nothing else to say
    /// (054 FR-001).
    #[must_use]
    pub fn quiet(mut self, on: bool) -> Self {
        self.is_quiet = on;
        self
    }

    /// Plans the runtime on `machine` in `environment`.
    ///
    /// # Errors
    ///
    /// [`StartError::NoCpus`] for an empty mask, [`StartError::Memory`] when the memory per core does not fit,
    /// [`StartError::Environment`] for an invalid `RT_CORES` and [`StartError::Backend`] for an invalid `RT_REACTOR`.
    pub fn build_on(self, machine: &Machine, environment: &Environment) -> Result<Runtime, StartError> {
        let request = Request { rt_cores: environment.rt_cores.clone(), ..self.request };
        let plan = cores::plan(machine, &request)?;
        let backend = backend::choose(environment.rt_reactor.as_deref(), self.backend, environment.probe)?;
        let threads = self.blocking_threads.unwrap_or(MIN_BLOCKING_THREADS.max(2 * plan.cores));
        Ok(Runtime {
            plan,
            backend,
            blocking_threads: threads,
            blocking_queue: self.blocking_queue.unwrap_or(DEFAULT_BLOCKING_QUEUE),
            task_quota: self.task_quota.unwrap_or(DEFAULT_TASK_QUOTA),
            stall_threshold: self.stall_threshold.unwrap_or(DEFAULT_STALL_THRESHOLD),
            is_quiet: self.is_quiet,
        })
    }
}

/// What the runtime reads from the environment besides the machine's files: `RT_CORES`, `RT_REACTOR` and the probe of
/// the kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// The value of `RT_CORES`, if set.
    pub rt_cores: Option<String>,
    /// The value of `RT_REACTOR`, if set.
    pub rt_reactor: Option<String>,
    /// The kernel release and whether `io_uring_setup` works.
    pub probe: Probe,
}

/// A planned runtime, ready to run.
#[derive(Debug, Clone)]
pub struct Runtime {
    plan: Plan,
    backend: Choice,
    blocking_threads: u32,
    blocking_queue: u32,
    task_quota: Duration,
    stall_threshold: Duration,
    is_quiet: bool,
}

impl Runtime {
    /// A builder with the defaults of the data model of 002.
    #[must_use]
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// The number of cores.
    #[must_use]
    pub fn cores(&self) -> u32 {
        self.plan.cores
    }

    /// The plan of the cores: CPUs, NUMA nodes and memory.
    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The reactor backend the runtime starts with and why.
    #[must_use]
    pub fn backend(&self) -> &Choice {
        &self.backend
    }

    /// The number of blocking threads.
    #[must_use]
    pub fn blocking_threads(&self) -> u32 {
        self.blocking_threads
    }

    /// The length of each core's queue of blocking calls.
    #[must_use]
    pub fn blocking_queue(&self) -> u32 {
        self.blocking_queue
    }

    /// The time after which a task should yield.
    #[must_use]
    pub fn task_quota(&self) -> Duration {
        self.task_quota
    }

    /// The time a task may hold its core before the stall detector logs its stack.
    #[must_use]
    pub fn stall_threshold(&self) -> Duration {
        self.stall_threshold
    }

    /// The command line the engine starts with, after `program`: the core count, the CPUs or no pinning, the memory
    /// of all cores, the task quota, the stall threshold, the reactor backend and what is logged: the engine logs its
    /// warnings and errors, and the runtime also its notes. With one NUMA node every page is near every core, so the
    /// engine does not bind the memory, which a container has no permission for.
    #[must_use]
    pub fn engine_args(&self, program: &str) -> Vec<String> {
        let mut args = vec![program.to_owned(), format!("--smp={}", self.plan.cores)];
        let cpus: Vec<String> = self.plan.cpus.iter().flatten().map(u32::to_string).collect();
        if cpus.is_empty() {
            args.push("--thread-affinity=false".to_owned());
        } else {
            args.push(format!("--cpuset={}", cpus.join(",")));
        }
        args.push(format!("--memory={}", self.plan.memory_per_core * u64::from(self.plan.cores)));
        args.push(format!("--task-quota-ms={}", self.task_quota.as_secs_f64() * 1000.0));
        args.push(format!("--blocked-reactor-notify-ms={}", self.stall_threshold.as_millis()));
        args.push(format!("--reactor-backend={}", self.backend.backend.name()));
        if self.plan.nodes.iter().all(Option::is_none) {
            args.push("--mbind=false".to_owned());
        }
        args.push("--default-log-level=warn".to_owned());
        let level = if self.is_quiet { "warn" } else { "info" };
        args.push(format!("--logger-log-level={}={level}", rt_names::PRODUCT));
        args
    }
}
