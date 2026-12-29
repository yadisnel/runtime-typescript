//! The operations that `std/web/served.ts` asks for about a request of the server (010 `contracts/api-rt-abi-calls.md`),
//! numbered as there. Each one takes the number of the request; one that the server has forgotten changes nothing.

use rt_abi::calls::{Answer, Asked, Ended, Module};
use rt_abi::request_entry::{Left, hold, left, left_now, release, set_limit};

/// The module that `rt_request_module` gives.
pub static MODULE: Module = Module { start, now, stop };

/// An operation; its number is its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes also the milliseconds that the request has from its start.
    Limit,
    /// Keeps the request after its answer.
    Hold,
    /// Ends what a `Hold` keeps.
    Release,
    /// Gives 1 when the client has gone, 2 when the program is late, and 0 while somebody waits.
    Left,
    /// The same, once nobody waits. It is the only operation that waits.
    Watch,
}

impl Operation {
    const ALL: [Self; 5] = [Self::Limit, Self::Hold, Self::Release, Self::Left, Self::Watch];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if rt_engine::engine::core::reactor::engine_is_ready() {
        return rt_runtime::calls::run(asked.id, watch(asked));
    }
    rt_abi::calls::finish_now(asked.id, watch(asked));
}

fn stop() {}

/// The answer for the reason `left`.
fn reason(left: Option<Left>) -> Answer {
    let number = match left {
        None => 0,
        Some(Left::Client) => 1,
        Some(Left::Time) => 2,
    };
    Answer::of_numbers(vec![number])
}

/// Runs [`Operation::Watch`].
///
/// # Errors
///
/// An empty answer for another operation.
pub async fn watch(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let id = asked.arguments().number();
    if operation == Some(Operation::Watch) { Ok(reason(left(id).await)) } else { Err(Answer::default()) }
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// An empty answer for one that waits.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let id = given.number();
    match operation {
        Some(Operation::Limit) => set_limit(id, given.given().unwrap_or_default()),
        Some(Operation::Hold) => hold(id),
        Some(Operation::Release) => release(id),
        Some(Operation::Left) => return Ok(reason(left_now(id))),
        Some(Operation::Watch) | None => return Err(Answer::default()),
    }
    Ok(Answer::default())
}
