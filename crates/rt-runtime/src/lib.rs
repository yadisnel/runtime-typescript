//! The runtime of rt programs (002): it starts one engine thread per core and gives the standard library its cores,
//! listeners, handover, signals, blocking pool and hooks.
//!
//! [`Runtime::builder`] collects the settings, [`Builder::build`] reads the machine and plans the cores
//! ([`cores`]), and `Runtime::run` starts the engine with the options of [`Runtime::engine_args`] alone: neither the
//! program's arguments nor the engine's configuration files reach it.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

pub mod cores;
#[cfg(target_os = "linux")]
mod run;

#[cfg(target_os = "linux")]
pub use run::{CoreId, core_count, core_id};

use cores::{CoresError, Machine, Plan, Request};

/// The default time after which a task should yield (data model of 002).
const DEFAULT_TASK_QUOTA: Duration = Duration::from_micros(500);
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

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cause = match self {
            StartError::NoCpus => CoresError::NoCpus,
            StartError::Memory { per_core, cores, available } => {
                CoresError::Memory { per_core: *per_core, cores: *cores, available: *available }
            }
            StartError::Environment(error) => error.clone(),
        };
        write!(f, "the runtime cannot start: {cause}")
    }
}

impl std::error::Error for StartError {}

/// The settings of a runtime before it reads the machine.
#[derive(Debug, Clone, Default)]
pub struct Builder {
    request: Request,
    backend: Option<Backend>,
    blocking: Option<(u32, u32)>,
    task_quota: Option<Duration>,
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
        self.blocking = Some((threads, queue_per_core));
        self
    }

    /// Sets the time after which a task should yield.
    #[must_use]
    pub fn task_quota(mut self, quota: Duration) -> Self {
        self.task_quota = Some(quota);
        self
    }

    /// Plans the runtime on `machine`, with `rt_cores` the value of `RT_CORES` if set.
    ///
    /// # Errors
    ///
    /// [`StartError::NoCpus`] for an empty mask, [`StartError::Memory`] when the memory per core does not fit, and
    /// [`StartError::Environment`] for an invalid `RT_CORES`.
    pub fn build_on(self, machine: &Machine, rt_cores: Option<String>) -> Result<Runtime, StartError> {
        let request = Request { rt_cores, ..self.request };
        let plan = cores::plan(machine, &request)?;
        let (threads, queue) =
            self.blocking.unwrap_or((MIN_BLOCKING_THREADS.max(2 * plan.cores), DEFAULT_BLOCKING_QUEUE));
        Ok(Runtime {
            plan,
            backend: self.backend,
            blocking_threads: threads,
            blocking_queue: queue,
            task_quota: self.task_quota.unwrap_or(DEFAULT_TASK_QUOTA),
        })
    }
}

/// A planned runtime, ready to run.
#[derive(Debug, Clone)]
pub struct Runtime {
    plan: Plan,
    backend: Option<Backend>,
    blocking_threads: u32,
    blocking_queue: u32,
    task_quota: Duration,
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

    /// The forced reactor backend, if any.
    #[must_use]
    pub fn backend(&self) -> Option<Backend> {
        self.backend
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

    /// The command line the engine starts with, after `program`: the core count, the CPUs or no pinning, the memory
    /// of all cores, the task quota and the forced backend.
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
        if let Some(backend) = self.backend {
            args.push(format!("--reactor-backend={}", backend.name()));
        }
        args
    }
}
