//! The operations that `std/web/served.ts` asks for about a request of the server (`contracts/api-rt-abi-calls.md`),
//! numbered as there. Each one takes the number of the request; one that the server has forgotten changes nothing.

use std::cell::RefCell;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::rc::Rc;

use rt_abi::calls::{Answer, Asked, AtEnd, Buffer, Ended, Module};
use rt_abi::request_entry::{
    Left, Logged, hint, hold, keep, kept, kept_of, left, left_now, read, release, set_limit, set_logged, set_route,
    take_body,
};
use rt_std_assets::media::media_type;
use rt_std_fs::Error;
use rt_std_fs::calls::{closed, failed};

use crate::accepted_calls;
use crate::ahead_calls;
use crate::compress::{self, After};
use crate::date;
use crate::decode::decoded;
use crate::drain;
use crate::figures;
use crate::files::{Opened, open};
use crate::limits::BodyLimits;
use crate::sending::Sending;
use crate::servers::{self, Own};
use crate::still_calls;
use crate::traffic;
use crate::upload::{self, Upload};

/// The kinds of a body, as `std/web/received_body.ts` has them.
const NO_BODY: i64 = 0;
const TEXT: i64 = 1;
const DATA: i64 = 2;
/// It is on its way.
const LARGE: i64 = 3;
/// It does not come, and its length is the status of the answer.
const REFUSED: i64 = 4;
/// The number of a request that the program has made, which no server knows.
const NO_REQUEST: i64 = 0;

/// The module that `rt_request_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// The operation that takes the links of the page of the request, which its client gets before the answer when the
/// program has to wait. Its number is after those of [`accepted_calls`].
const HINT: i64 = 33;
/// The operation that waits for the next bytes of a body that is on its way, and takes the most bytes of it. Gives them as
/// [`DATA`], none at the end, or the status as [`Operation::Allow`] does.
const PART: i64 = 44;
// Each operation has a number of its own.
const _: () = assert!(ahead_calls::LEAVE < servers::FIRST && servers::LAST < PART);

/// An operation; its number is its place. After them come those of [`accepted_calls`], [`HINT`],
/// those of [`still_calls`], those of [`ahead_calls`] and those of [`servers`].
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
    /// The same, once nobody waits. This one, [`Self::File`], [`Self::Read`], [`Self::Write`],
    /// [`Self::Allow`], [`Self::Stray`] and [`Self::Drain`] are the operations that wait.
    Watch,
    /// Gives how many cores answer requests. It takes the number of a request as the others do.
    Cores,
    /// Opens the file at a path for the answer of the request. Gives its place among the files of the request and its
    /// length; its tag, the date of its last change and its type. The request 0, which is of no server, gets its bytes too.
    File,
    /// Gives the bytes of the file at a place of the request from another place on, and none at its end.
    Read,
    /// Leaves some bytes for the body of the answer. Gives their place.
    Bytes,
    /// Begins a body in chunks. Gives its place.
    Stream,
    /// Gives the body at a place its next chunk, once the connection has taken the one before. Gives 0 when nobody
    /// takes it.
    Write,
    /// Ends the body at a place; takes also whether it is whole.
    Finish,
    /// Begins an encoder of the coding with a name; takes also its level. Gives its number.
    Encode,
    /// Gives an encoder a piece, with the number of what goes after it. Gives the bytes that are ready.
    Squeeze,
    /// Leaves an encoder.
    Leave,
    /// Gives the body of the request, once: its kind, its length and its content.
    Body,
    /// Takes the most bytes of a body that is on its way, and gives it as [`Self::Body`] when it comes. It waits.
    Allow,
    /// Decodes some bytes of the coding with a name, up to so many: with a number below zero, those of `limits.body`.
    /// Gives them as [`Self::Body`].
    Decode,
    /// Gives the limits of the bodies: the bytes of one, and of a form the parts, the files and the bytes of each part.
    /// It takes the number of a request as the others do.
    Sizes,
    /// Takes the number of the level of the line that the log has of the request; one below zero is of no line.
    Log,
    /// Takes the pattern of the route of the request, for the log.
    Route,
    /// Gives the numbers of the requests of this core, as [`traffic::Traffic::answer`] has them. It takes the number of a
    /// request as the others do.
    Traffic,
    /// Gives the numbers of the heap and of the engine of this core, as [`figures::answer`] has them. It takes the number of a
    /// request as the others do.
    Figures,
    /// Waits for the next error of a promise that nobody awaits, as [`rt_abi::stray::listen`] gives it.
    Stray,
    /// Gives 1 when the server of the request begins to end. It waits.
    Drain,
}

impl Operation {
    const ALL: [Self; 25] = [
        Self::Limit,
        Self::Hold,
        Self::Release,
        Self::Left,
        Self::Watch,
        Self::Cores,
        Self::File,
        Self::Read,
        Self::Bytes,
        Self::Stream,
        Self::Write,
        Self::Finish,
        Self::Encode,
        Self::Squeeze,
        Self::Leave,
        Self::Body,
        Self::Allow,
        Self::Decode,
        Self::Sizes,
        Self::Log,
        Self::Route,
        Self::Traffic,
        Self::Figures,
        Self::Stray,
        Self::Drain,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

fn start(asked: Asked) {
    if Operation::of(&asked) == Some(Operation::Stray) {
        return rt_abi::stray::listen(asked.id);
    }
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
    left.map_or_else(|| Answer::of_numbers(vec![0]), Left::answer)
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

/// Runs [`Operation::Write`] for the body at `place` of the request `id`.
async fn write(id: i64, place: Option<usize>, chunk: Vec<u8>) -> Ended {
    let is_taken = match place.and_then(|place| kept::<Sending>(id, place)) {
        Some(sending) => sending.push(chunk).await,
        None => false,
    };
    Ok(Answer::of_numbers(vec![is_taken.into()]))
}

/// Runs [`Operation::Finish`] for the body at `place` of the request `id`.
fn finish(id: i64, place: Option<usize>, is_whole: bool) {
    if let Some(sending) = place.and_then(|place| kept::<Sending>(id, place)) {
        sending.finish(is_whole);
    }
}

/// The place of `thing` in the request `id`; an empty answer when nobody waits for the one of the request.
fn placed(id: i64, thing: Rc<dyn std::any::Any>) -> Ended {
    let place = keep(id, thing).and_then(|place| i64::try_from(place).ok());
    place.map(|place| Answer::of_numbers(vec![place])).ok_or_else(Answer::default)
}

/// The answer with a body: its kind, its length, and its bytes or its text.
fn body_answer(body: Vec<u8>) -> Answer {
    let length = i64::try_from(body.len()).unwrap_or(i64::MAX);
    if body.is_empty() {
        return Answer::of_numbers(vec![NO_BODY, length]);
    }
    match String::from_utf8(body) {
        Ok(text) => Answer { numbers: vec![TEXT, length], texts: vec![text], ..Answer::default() },
        Err(error) => {
            let bytes = vec![Buffer::Outside(error.into_bytes())];
            Answer { numbers: vec![DATA, length], bytes, ..Answer::default() }
        }
    }
}

/// Runs [`Operation::Body`] for the request `id`.
fn body(id: i64) -> Answer {
    if read(id, |received| received.is_large) { Answer::of_numbers(vec![LARGE, 0]) } else { body_answer(take_body(id)) }
}

/// Runs [`Operation::Allow`] for the request `id`, which takes `max_body` bytes.
async fn allow(id: i64, max_body: Option<usize>) -> Answer {
    let arrived = match kept::<Upload>(id, upload::PLACE) {
        Some(upload) => upload.take(max_body.unwrap_or_default()).await,
        None => Err(upload::BAD_REQUEST),
    };
    arrived_answer(arrived)
}

/// Runs [`PART`] for the request `id`, which takes `max_body` bytes.
async fn part(id: i64, max_body: Option<usize>) -> Answer {
    let arrived = match kept::<Upload>(id, upload::PLACE) {
        Some(upload) => upload.part(max_body.unwrap_or_default()).await,
        None => Err(upload::BAD_REQUEST),
    };
    match arrived {
        Ok(bytes) => {
            let length = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
            Answer { numbers: vec![DATA, length], bytes: vec![Buffer::Outside(bytes)], ..Answer::default() }
        }
        Err(status) => Answer::of_numbers(vec![REFUSED, status.into()]),
    }
}

/// The answer with a body, or with the status that it has instead.
fn arrived_answer(arrived: Result<Vec<u8>, u16>) -> Answer {
    match arrived {
        Ok(body) => body_answer(body),
        Err(status) => Answer::of_numbers(vec![REFUSED, status.into()]),
    }
}

/// Runs [`Operation::Decode`] for `body`, which came with the request `id` in the coding `name`.
fn decode(id: i64, name: &str, body: &[u8], limit: Option<usize>) -> Answer {
    let of_server = || kept_of::<Own>(id).map_or_else(|| BodyLimits::current().body, |own| own.body);
    let limit = limit.unwrap_or_else(|| usize::try_from(of_server()).unwrap_or(usize::MAX));
    arrived_answer(decoded(name, body, limit))
}

/// Runs [`Operation::Sizes`].
fn sizes() -> Answer {
    let BodyLimits { body, parts, files, part } = BodyLimits::current();
    let numbers = [body, parts, files, part].map(|limit| i64::try_from(limit).unwrap_or(i64::MAX));
    Answer::of_numbers(numbers.to_vec())
}

/// Runs an operation that waits.
///
/// # Errors
///
/// The error of a file, as `rt:fs` gives it, and an empty answer for an operation that does not wait.
pub async fn wait(asked: Asked) -> Ended {
    if asked.operation == PART {
        let mut given = asked.arguments();
        return Ok(part(given.number(), given.given()).await);
    }
    if ahead_calls::waits(&asked) {
        return ahead_calls::wait(asked).await;
    }
    if still_calls::has(&asked) {
        return still_calls::wait(asked).await;
    }
    if servers::has(&asked) {
        return servers::wait(asked).await;
    }
    let Some(operation) = Operation::of(&asked) else { return accepted_calls::wait(asked).await };
    let mut given = asked.arguments();
    let id = given.number();
    match operation {
        Operation::Watch => Ok(reason(left(id).await)),
        Operation::File => file(id, given.text()).await,
        Operation::Read => chunk(id, given.given(), given.given()).await,
        Operation::Write => write(id, given.given(), given.data()).await,
        Operation::Allow => Ok(allow(id, given.given()).await),
        Operation::Drain => {
            match kept_of::<Own>(id) {
                Some(own) => own.drain.begun().await,
                None => drain::begun().await,
            }
            Ok(Answer::of_numbers(vec![1]))
        }
        _ => Err(Answer::default()),
    }
}

/// Runs [`HINT`].
fn hinted(asked: Asked) -> Answer {
    let mut given = asked.arguments();
    hint(given.number(), given.texts());
    Answer::default()
}

/// Runs one that never waits of those that come after [`Operation`].
fn now_of_others(asked: Asked) -> Ended {
    if asked.operation == HINT {
        return Ok(hinted(asked));
    }
    if ahead_calls::is_now(&asked) {
        return Ok(ahead_calls::now(asked));
    }
    if still_calls::has(&asked) {
        return still_calls::now(asked);
    }
    if servers::has(&asked) {
        return servers::now(asked);
    }
    accepted_calls::now(asked)
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// An empty answer for one that waits.
pub fn now(asked: Asked) -> Ended {
    let Some(operation) = Operation::of(&asked) else { return now_of_others(asked) };
    let mut given = asked.arguments();
    let id = given.number();
    match operation {
        Operation::Limit => set_limit(id, given.given().unwrap_or_default()),
        Operation::Hold => hold(id),
        Operation::Release => release(id),
        Operation::Left => return Ok(reason(left_now(id))),
        Operation::Cores => return Ok(Answer::of_numbers(vec![cores()])),
        Operation::Bytes => return placed(id, Rc::new(RefCell::new(given.data()))),
        Operation::Stream => return placed(id, Rc::new(Sending::new(id))),
        Operation::Finish => finish(id, given.given(), given.flag()),
        Operation::Encode => {
            let level = given.given().unwrap_or_default();
            let number = compress::begin(&given.text(), level).ok_or_else(Answer::default)?;
            return Ok(Answer::of_numbers(vec![number]));
        }
        Operation::Squeeze => {
            let (encoder, after) = (given.number(), After::of(given.number()));
            return Ok(Answer::of_bytes(compress::feed(encoder, &given.data(), after)));
        }
        Operation::Leave => compress::leave(given.number()),
        Operation::Body => return Ok(body(id)),
        Operation::Decode => {
            let limit = given.given();
            return Ok(decode(id, &given.text(), &given.data(), limit));
        }
        Operation::Sizes => return Ok(sizes()),
        Operation::Traffic => return Ok(traffic::current()),
        Operation::Figures => return Ok(figures::current()),
        Operation::Log => set_logged(id, given.given().map_or(Logged::Never, Logged::At)),
        Operation::Route => set_route(id, given.text()),
        Operation::Watch
        | Operation::File
        | Operation::Read
        | Operation::Write
        | Operation::Allow
        | Operation::Stray
        | Operation::Drain => {
            return Err(Answer::default());
        }
    }
    Ok(Answer::default())
}
