//! The life of the process of an application: it starts, answers requests once every core listens, and finishes
//! those that it has when it is told to end or another process takes its place.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

pub use rt_abi::lifecycle::Phase;

const PHASES: [Phase; 4] = [Phase::Starting, Phase::Ready, Phase::Draining, Phase::Stopping];

static PHASE: AtomicU8 = AtomicU8::new(Phase::Starting as u8);

/// Where the process is.
#[must_use]
pub fn phase() -> Phase {
    PHASES[usize::from(PHASE.load(Ordering::Acquire))]
}

/// Goes on to `next`, unless the process is there or after; whether it did. A process does not go back.
pub fn advance(next: Phase) -> bool {
    PHASE.fetch_max(next as u8, Ordering::AcqRel) < next as u8
}

/// The option of an executable that takes the listeners of the process that serves.
const HANDOVER: &str = "--handover";

/// `--handover` comes without the path of its socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoPath;

impl fmt::Display for NoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{HANDOVER}` needs the path of a socket")
    }
}

impl std::error::Error for NoPath {}

/// Takes `--handover <path>` out of the arguments of a process, the program first, when it is the first one after it: the
/// others are of the program.
///
/// # Errors
///
/// [`NoPath`].
pub fn handover_of(mut arguments: Vec<OsString>) -> Result<(Vec<OsString>, Option<PathBuf>), NoPath> {
    if arguments.get(1).is_none_or(|first| first != HANDOVER) {
        return Ok((arguments, None));
    }
    let path = arguments.drain(1..arguments.len().min(3)).nth(1).filter(|path| !path.is_empty());
    path.map(|path| (arguments, Some(path.into()))).ok_or(NoPath)
}

#[cfg(target_os = "linux")]
pub(crate) use on_cores::{configure, follow_reloads, wake_all};
#[cfg(target_os = "linux")]
pub use on_cores::{core_is_ready, ending, is_ready, is_replacing, ready, start_hooks, stop_hooks, take_listeners};

#[cfg(target_os = "linux")]
mod on_cores {
    use std::cell::RefCell;
    use std::future::poll_fn;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Mutex, OnceLock, PoisonError};
    use std::task::{Poll, Waker};
    use std::time::Duration;

    use rt_abi::lifecycle::{self, Migrations, Step, begin, ended};

    use super::{Phase, advance, phase};
    use crate::handover_io::{Taken, handover_listen_and, handover_receive};
    use crate::{inherit, systemd};

    /// Where this process gives its listeners to the next one.
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    /// The process before, which waits to know whether this one serves.
    static BEFORE: Mutex<Option<Taken>> = Mutex::new(None);
    static READY_CORES: AtomicU32 = AtomicU32::new(0);
    static CONFIGURED_CORES: AtomicU32 = AtomicU32::new(0);

    thread_local! {
        /// The tasks of the core that wait for the process to be ready.
        static WAITS: RefCell<Vec<Waker>> = const { RefCell::new(Vec::new()) };
    }

    /// Runs the hooks of `step` on this core, and gives the stacks of their errors.
    async fn run(step: Step) -> Vec<String> {
        run_begun(step, begin(step, crate::core_id().0)).await
    }

    /// The same for a step that has begun, or not when nobody waits for it.
    async fn run_begun(step: Step, has_begun: bool) -> Vec<String> {
        if !has_begun {
            return Vec::new();
        }
        crate::turns::run_microtasks();
        ended(step).await
    }

    /// Reads the settings of a server and runs its migrations on core 0. No core goes on, to listen, until all of them
    /// have done it. When something fails the process ends.
    pub async fn configure(migrations: Migrations) {
        let core = crate::core_id().0;
        let migrations = if core == 0 { migrations } else { Migrations::Never };
        if let Some(error) = run_begun(Step::Configure, lifecycle::configure(core, migrations)).await.first() {
            rt_abi::fail::end_uncaught(error);
        }
        if CONFIGURED_CORES.fetch_add(1, Ordering::AcqRel) + 1 == crate::core_count() {
            wake_all();
        }
        // A process that has to end before goes on to end.
        until(|| CONFIGURED_CORES.load(Ordering::Acquire) == crate::core_count() || is_ready()).await;
    }

    /// Runs the hooks of the start. A process that cannot start ends. When the process has to end before they do, it does
    /// not wait for them: one may never end.
    pub async fn start_hooks() {
        let mut hooks = std::pin::pin!(run(Step::Start));
        let mut end = std::pin::pin!(ending());
        let errors = poll_fn(|context| match hooks.as_mut().poll(context) {
            Poll::Ready(errors) => Poll::Ready(errors),
            Poll::Pending => end.as_mut().poll(context).map(|()| Vec::new()),
        });
        if let Some(error) = errors.await.first() {
            rt_abi::fail::end_uncaught(error);
        }
    }

    /// Waits until the process has to end.
    pub async fn ending() {
        until(|| phase() >= Phase::Draining).await;
    }

    /// Runs the hooks of the end for `limit` at most; whether all of them went well.
    pub async fn stop_hooks(limit: Duration) -> bool {
        advance(Phase::Stopping);
        let mut hooks = std::pin::pin!(run(Step::Stop));
        let mut alarm = crate::Alarm::default();
        alarm.set(limit);
        let errors = poll_fn(|context| match hooks.as_mut().poll(context) {
            Poll::Ready(errors) => Poll::Ready(errors),
            Poll::Pending => {
                alarm.poll_rung(context).map(|()| vec![format!("an `onStop` hook did not end in {limit:?}")])
            }
        });
        let errors = errors.await;
        for error in &errors {
            rt_abi::console_entry::complain(&format!("error: {}: {error}", crate::core_id()));
        }
        errors.is_empty()
    }

    /// Runs the hooks of a reload on this core.
    fn reload() {
        crate::spawn(async {
            for error in run(Step::Reload).await {
                rt_abi::console_entry::complain(&format!("error: {}: {error}", crate::core_id()));
            }
        });
    }

    /// Runs the hooks of a reload each time that `SIGHUP` comes.
    pub(crate) fn follow_reloads() {
        crate::signals::on_reload(reload);
    }

    /// Whether the process answers requests, or did.
    #[must_use]
    pub fn is_ready() -> bool {
        phase() != Phase::Starting
    }

    /// Waits until every core is ready, or the process has to end before.
    pub async fn ready() {
        until(is_ready).await;
    }

    /// Waits until `is_so`, which is asked each time that [`wake_all`] runs.
    async fn until(is_so: fn() -> bool) {
        poll_fn(|context| {
            if is_so() {
                return Poll::Ready(());
            }
            WAITS.with_borrow_mut(|waits| waits.push(context.waker().clone()));
            // The last core may have changed it between the two.
            if is_so() { Poll::Ready(()) } else { Poll::Pending }
        })
        .await;
    }

    /// Wakes what waits on every core for the process to be ready.
    pub(crate) fn wake_all() {
        rt_engine::engine::core::alien::run_on_every_shard(|| WAITS.take().into_iter().for_each(Waker::wake));
    }

    /// Whether another process serves until this one is ready.
    #[must_use]
    pub fn is_replacing() -> bool {
        BEFORE.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    /// Takes the listeners of the process that serves at `path`, which goes on until every core of this one listens. With
    /// nobody there, the process starts as any other, and the next one finds it there.
    ///
    /// # Errors
    ///
    /// What the process before sent, or did not send, when somebody is there.
    pub fn take_listeners(path: PathBuf) -> io::Result<()> {
        let taken = match handover_receive(&path) {
            Ok(taken) => Some(taken),
            Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => None,
            Err(error) => return Err(error),
        };
        *BEFORE.lock().unwrap_or_else(PoisonError::into_inner) = taken;
        let _ = PATH.set(path);
        Ok(())
    }

    /// Notes that the current core listens and has run the hooks of its start. With the last one, the process is ready and
    /// takes the place of the one before.
    pub fn core_is_ready() {
        if READY_CORES.fetch_add(1, Ordering::AcqRel) + 1 != crate::core_count() || !advance(Phase::Ready) {
            return;
        }
        wake_all();
        // An address of the process before that this one does not listen on would keep connections that nobody accepts.
        inherit::close_all();
        // It waits for other processes, which no core does.
        let started = std::thread::Builder::new().name("rt-ready".into()).spawn(|| {
            // Who starts this process may send it requests at once, and none of them has to reach the one before.
            let pid = std::process::id();
            let is_another = replace(pid);
            systemd::notify(systemd::READY);
            if let Some(period) = systemd::period(|name| std::env::var(name).ok(), (!is_another).then_some(pid)) {
                keep_alive(period);
            }
        });
        if let Err(error) = started {
            eprintln!("error: the process cannot say that it is ready: {error}");
        }
    }

    /// Ends the process before, if there is one, and waits for the next one in the place of this one, which is `pid`; whether
    /// there was one before.
    fn replace(pid: u32) -> bool {
        let before = BEFORE.lock().unwrap_or_else(PoisonError::into_inner).take();
        let is_another = before.is_some();
        if is_another {
            // Before the other one ends, for a service whose main process ends is over.
            systemd::notify(&systemd::main_is(pid));
        }
        if let Some(Err(error)) = before.map(Taken::confirm) {
            // It ended on its own, so its place is free.
            eprintln!("warning: the process before did not hear that this one serves: {error}");
        }
        if let Some(path) = PATH.get()
            && let Err(error) = give_at(path)
        {
            eprintln!("error: no other process can take the listeners at `{}`: {error}", path.display());
        }
        is_another
    }

    fn give_at(path: &Path) -> io::Result<()> {
        // When another process serves, this one drains.
        let server = handover_listen_and(path, || {
            advance(Phase::Draining);
            wake_all();
        })?;
        std::thread::Builder::new().name("rt-replaced".into()).spawn(move || {
            if let Err(error) = server.wait() {
                eprintln!("error: no other process can take the listeners: {error}");
            }
        })?;
        Ok(())
    }

    /// Says that the process is alive while core 0 answers: a core that does not is what the watchdog is for.
    fn keep_alive(period: Duration) {
        loop {
            let (sender, receiver) = std::sync::mpsc::channel();
            let is_asked = rt_engine::engine::core::alien::run_on_shard(0, move || {
                let _ = sender.send(());
            });
            // Without cores the process ends, and with one that does not answer systemd has nothing to hear.
            if !is_asked || receiver.recv().is_err() {
                return;
            }
            systemd::notify(systemd::ALIVE);
            std::thread::sleep(period);
        }
    }
}
