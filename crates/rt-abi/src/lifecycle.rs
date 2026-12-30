//! The hooks that a program runs when its process starts, reloads its configuration and ends (054 FR-002, FR-005).
//! `std/http/lifecycle.ts` waits on each core for each step with a call that nothing counts as work, runs its hooks when
//! the step comes, and says how they ended.

use std::cell::RefCell;
use std::future::poll_fn;
use std::task::{Poll, Waker};
use std::time::Duration;

use crate::calls::{self, Answer, Asked, AtEnd, Ended, Module};
use crate::entry::{EntryPoint, named};

/// `shutdown.drain` of a project that does not set it: how long the requests have to end, and then the hooks.
pub const DRAIN: Duration = Duration::from_secs(30);

/// Where the process is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Phase {
    /// Some core does not listen yet.
    Starting,
    /// It answers requests.
    Ready,
    /// It finishes the requests that it has.
    Draining,
    /// No request is left, and the hooks of the end run.
    Stopping,
}

/// A step of the life of the process, by its number in `std/http/lifecycle.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The core is initialized and answers no request yet.
    Start,
    /// The core has no request left.
    Stop,
    /// The process was asked to read its configuration again.
    Reload,
    /// The modules of a server are initialized, and it does not listen yet: its settings are read.
    Configure,
}

impl Step {
    const ALL: [Self; 4] = [Self::Start, Self::Stop, Self::Reload, Self::Configure];

    fn of(number: i64) -> Option<Self> {
        usize::try_from(number).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

/// Whether a server runs the migrations of its database before it listens, by its number in `std/sql/start.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Migrations {
    /// The project does not ask for it.
    Never,
    /// `migrate = true`.
    Always,
    /// When there is a database and a folder with migrations: a development build whose project does not say it.
    IfAny,
}

/// The operations, by their numbers in `std/http/lifecycle.ts`. This one takes a step and ends when the step comes.
const WAIT: i64 = 0;
/// Takes a step and the stacks of the errors of its hooks. It never waits.
const DONE: i64 = 1;

/// The operations that `rt_lifecycle_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// What a core knows of a step.
#[derive(Debug, Default)]
struct Place {
    /// The call of the program that waits for it.
    waits: Option<i64>,
    is_running: bool,
    errors: Vec<String>,
    /// Who waits for the end of its hooks.
    asks: Option<Waker>,
}

thread_local! {
    static PLACES: RefCell<[Place; 4]> = RefCell::default();
}

fn with<R>(step: Step, f: impl FnOnce(&mut Place) -> R) -> R {
    PLACES.with_borrow_mut(|places| f(&mut places[step as usize]))
}

fn start(asked: Asked) {
    let id = asked.id;
    let step =
        Some(asked).filter(|asked| asked.operation == WAIT).and_then(|asked| Step::of(asked.arguments().number()));
    let Some(step) = step else {
        calls::finish(id, Err(Answer::default()));
        return;
    };
    // The process may end while the program waits, and a request that waits may end before.
    calls::set_aside(id);
    with(step, |place| place.waits = Some(id));
}

fn now(asked: Asked) -> Ended {
    let is_done = asked.operation == DONE;
    let mut given = asked.arguments();
    let step = Step::of(given.number()).filter(|_| is_done).ok_or_else(Answer::default)?;
    let errors = given.texts();
    let asks = with(step, |place| {
        place.is_running = false;
        place.errors = errors;
        place.asks.take()
    });
    asks.into_iter().for_each(Waker::wake);
    Ok(Answer::default())
}

fn stop() {
    PLACES.take();
}

/// Starts the hooks of `step` on the core number `core`, which is this one; whether the program has any place for them. Their code is in the microtasks,
/// which are for the caller to run.
pub fn begin(step: Step, core: u32) -> bool {
    come(step, vec![core.into()])
}

/// [`begin`] for [`Step::Configure`], whose hooks know whether to run the migrations.
pub fn configure(core: u32, migrations: Migrations) -> bool {
    come(Step::Configure, vec![core.into(), migrations as i64])
}

fn come(step: Step, told: Vec<i64>) -> bool {
    let id = with(step, |place| {
        let id = place.waits.take();
        place.is_running = id.is_some();
        id
    });
    id.is_some_and(|id| calls::finish(id, Ok(Answer::of_numbers(told))))
}

/// Waits until the hooks that [`begin`] started end, and gives the stacks of their errors.
pub async fn ended(step: Step) -> Vec<String> {
    poll_fn(|context| {
        with(step, |place| {
            if place.is_running {
                place.asks = Some(context.waker().clone());
                return Poll::Pending;
            }
            Poll::Ready(std::mem::take(&mut place.errors))
        })
    })
    .await
}

/// The address of the operations.
#[unsafe(no_mangle)]
pub extern "C" fn rt_lifecycle_module() -> i64 {
    MODULE.address()
}

pub(crate) fn lifecycle_entry_points() -> [EntryPoint; 1] {
    named![rt_lifecycle_module]
}
