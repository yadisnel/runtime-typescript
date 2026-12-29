//! The operations that `std/web/served.ts` asks for about a request of the server (010 `contracts/api-rt-abi-calls.md`),
//! numbered as there. Each one takes the number of the request; one that the server has forgotten changes nothing.

#[cfg(target_os = "linux")]
use std::path::Path;
use std::rc::Rc;

use rt_abi::calls::{Answer, Asked, Buffer, Ended, Module};
use rt_abi::request_entry::{Left, hold, keep, kept, left, left_now, release, set_limit};
use rt_std_assets::media::media_type;
use rt_std_fs::Error;
use rt_std_fs::calls::{closed, failed};

use crate::date;
use crate::files::{Opened, open};

/// The number of a request that the program has made, which no server knows.
const NO_REQUEST: i64 = 0;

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
    /// The same, once nobody waits. This one, [`Self::File`] and [`Self::Read`] are the operations that wait.
    Watch,
    /// Gives how many cores answer requests. It takes the number of a request as the others do.
    Cores,
    /// Opens the file at a path for the answer of the request. Gives its place among the files of the request and its
    /// length; its tag, the date of its last change and its type. The request 0, which is of no server, gets its bytes too.
    File,
    /// Gives the bytes of the file at a place of the request from another place on, and none at its end.
    Read,
}

impl Operation {
    const ALL: [Self; 8] =
        [Self::Limit, Self::Hold, Self::Release, Self::Left, Self::Watch, Self::Cores, Self::File, Self::Read];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if rt_engine::engine::core::reactor::engine_is_ready() {
        return rt_runtime::calls::run(asked.id, wait(asked));
    }
    rt_abi::calls::finish_now(asked.id, wait(asked));
}

fn stop() {}

/// How many cores answer requests; one outside a server.
fn cores() -> i64 {
    #[cfg(target_os = "linux")]
    if rt_engine::engine::core::reactor::engine_is_ready() {
        return i64::from(rt_runtime::core_count());
    }
    1
}

/// The answer for the reason `left`.
fn reason(left: Option<Left>) -> Answer {
    let number = match left {
        None => 0,
        Some(Left::Client) => 1,
        Some(Left::Time) => 2,
    };
    Answer::of_numbers(vec![number])
}

/// Runs `call`, which works with the file at `path` and may block, without stopping the core.
#[cfg(target_os = "linux")]
async fn off_core<T: Send + 'static>(
    path: &str,
    call: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    if !rt_engine::engine::core::reactor::engine_is_ready() {
        return call();
    }
    let ended = rt_runtime::spawn_blocking(call).await;
    ended.unwrap_or_else(|error| Err(Error::of_pool(&error, Path::new(path))))
}

/// Runs `call`, which works with the file at a path.
#[cfg(not(target_os = "linux"))]
fn off_core<T>(_: &str, call: impl FnOnce() -> Result<T, Error>) -> std::future::Ready<Result<T, Error>> {
    std::future::ready(call())
}

/// Runs [`Operation::File`] for the request `id`.
async fn file(id: i64, path: String) -> Ended {
    let (name, is_served) = (path.clone(), id != NO_REQUEST);
    let opened = off_core(&path, move || {
        let opened = open(&name)?;
        let bytes = if is_served { None } else { Some(opened.all()?) };
        Ok((opened, bytes))
    });
    let (opened, bytes) = opened.await.map_err(|error| failed(&error))?;
    let (media_type, _) = media_type(&path);
    let texts = vec![opened.tag.clone(), date::written(opened.modified), media_type.to_owned()];
    let length = i64::try_from(opened.length).unwrap_or(i64::MAX);
    if let Some(bytes) = bytes {
        return Ok(Answer { numbers: vec![0, length], texts, bytes: vec![Buffer::Outside(bytes)] });
    }
    // Nobody waits for the answer of a request that is forgotten.
    let place = keep(id, Rc::new(opened)).ok_or_else(Answer::default)?;
    Ok(Answer { numbers: vec![i64::try_from(place).unwrap_or(i64::MAX), length], texts, ..Answer::default() })
}

/// Runs [`Operation::Read`] for the file at `place` of the request `id`, from its byte `first` on.
async fn chunk(id: i64, place: Option<usize>, first: Option<u64>) -> Ended {
    let opened = place.and_then(|place| kept::<Opened>(id, place));
    let (Some(opened), Some(first)) = (opened, first) else { return Err(failed(&closed())) };
    off_core("", opened.chunk(first)).await.map(Answer::of_bytes).map_err(|error| failed(&error))
}

/// Runs an operation that waits.
///
/// # Errors
///
/// The error of a file, as `rt:fs` gives it, and an empty answer for an operation that does not wait.
pub async fn wait(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let id = given.number();
    match operation {
        Some(Operation::Watch) => Ok(reason(left(id).await)),
        Some(Operation::File) => file(id, given.text()).await,
        Some(Operation::Read) => chunk(id, given.given(), given.given()).await,
        _ => Err(Answer::default()),
    }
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
        Some(Operation::Cores) => return Ok(Answer::of_numbers(vec![cores()])),
        Some(Operation::Watch | Operation::File | Operation::Read) | None => return Err(Answer::default()),
    }
    Ok(Answer::default())
}
