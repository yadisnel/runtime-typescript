//! Starting the engine on the planned cores and running the program's `main` on each one (002 FR-007, FR-009).

use std::fmt;
use std::future::Future as StdFuture;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use rt_engine::engine::core::app_template::{AppTemplate, Config};
use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::metrics::{Description, make_gauge};
use rt_engine::engine::core::metrics_registration::MetricGroups;
use rt_engine::engine::core::posix::get_current_cpuset;
use rt_engine::engine::core::reactor::engine_is_ready;
use rt_engine::engine::core::shard_id::this_shard_id;
use rt_engine::engine::core::smp::Smp;

use crate::cores::Machine;
use crate::{Builder, Runtime, StartError};

/// The metric group of the runtime: its metrics are named `rt_<name>`.
const METRIC_GROUP: &str = "rt";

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

impl Builder {
    /// Reads the machine (the affinity mask of the calling thread, the cgroup limits, the memory, the NUMA nodes) and
    /// `RT_CORES`, and plans the runtime.
    ///
    /// # Errors
    ///
    /// [`StartError::NoCpus`] for an empty mask, [`StartError::Memory`] when the memory per core does not fit, and
    /// [`StartError::Environment`] for an invalid `RT_CORES` or a file of the machine that cannot be read.
    pub fn build(self) -> Result<Runtime, StartError> {
        let machine = Machine::read(Path::new("/"), get_current_cpuset().into_iter().collect())?;
        self.build_on(&machine, std::env::var(rt_names::env_var("CORES")).ok())
    }
}

impl Runtime {
    /// Starts one engine thread per core, runs `main` on each, and returns the exit code: 0 when every core returns 0,
    /// otherwise the first non-zero code, or the engine's own code when it fails to start.
    pub fn run<F, Fut>(self, main: F) -> i32
    where
        F: Fn(CoreId) -> Fut + Send + Sync + 'static,
        Fut: StdFuture<Output = i32> + 'static,
    {
        let program = std::env::args().next().unwrap_or_else(|| rt_names::PRODUCT.to_owned());
        let args = self.engine_args(&program);
        let pinned: Arc<Vec<bool>> = Arc::new((0..self.plan.cores).map(|core| self.plan.pinned(core)).collect());
        let main = Arc::new(main);
        let exit_code = Arc::new(AtomicI32::new(0));
        let mut app = AppTemplate::new(Config::default());
        // The runtime's settings come from the builder and the environment, never from the engine's files.
        app.set_configuration_reader(Box::new(|_| Ok(())));
        let first_code = Arc::clone(&exit_code);
        let engine_code = app.run(args, move || {
            let (main, exit_code, pinned) = (Arc::clone(&main), Arc::clone(&first_code), Arc::clone(&pinned));
            Smp::invoke_on_all(move || {
                let core = CoreId(this_shard_id());
                let is_pinned = pinned.get(core.0 as usize).copied().unwrap_or(false);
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
                let running = main(core);
                make_coroutine(async move {
                    registered?;
                    let result = running.await;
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
