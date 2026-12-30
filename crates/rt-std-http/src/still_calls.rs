//! The operations that `std/web/still_calls.ts` asks for about the pages that the build made. They go
//! on with the numbers of [`crate::accepted_calls::Operation`], and each one takes the number of its request.

use rt_abi::calls::{Answer, Asked, Buffer, Ended};
use rt_abi::request_entry::{keep, read};
use rt_std_assets::pages::Page;

use crate::shell::{Open, Shell, open};
use crate::stills::{current, made, replace};

/// The number of [`Operation::Current`].
const FIRST: i64 = 34;
/// The number of a request that the program has made, which no server knows.
const NO_REQUEST: i64 = 0;
/// The place of a page that goes with its bytes.
const NOWHERE: i64 = -1;

/// An operation; its number is its place after [`FIRST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes also a path, and whether the program reads the page. Gives no number when there is no such page; else its
    /// place among what the request keeps and its length, and the names and the values of its headers. The one that the
    /// program reads, and any for the request 0, has its bytes too.
    Current,
    /// Takes also a path, the nonce of the renderer, the page, and the names and the values of its headers. The core
    /// serves this page from now on. It waits.
    Replace,
    /// Takes also the path of a page with holes. Gives the length of its shell as the client of the request takes it and
    /// the number of the encoder of what goes after, or 0, with the name of the coding, or an empty one, and the bytes.
    /// Gives a length of 0 when there is no such page.
    Shell,
}

impl Operation {
    fn of(asked: &Asked) -> Option<Self> {
        match asked.operation.checked_sub(FIRST)? {
            0 => Some(Self::Current),
            1 => Some(Self::Replace),
            2 => Some(Self::Shell),
            _ => None,
        }
    }
}

/// Whether `asked` is for an operation of this module.
#[must_use]
pub fn has(asked: &Asked) -> bool {
    Operation::of(asked).is_some()
}

/// Runs [`Operation::Current`] for the page of `path`.
fn found(id: i64, path: &str, is_read: bool) -> Answer {
    let Some(page) = current(path) else { return Answer::default() };
    let texts = page.info.headers.iter().flat_map(|(name, value)| [name.clone(), value.clone()]).collect();
    let length = i64::try_from(page.plain.len()).unwrap_or(i64::MAX);
    if is_read || id == NO_REQUEST {
        let bytes = vec![Buffer::Outside(page.plain.to_vec())];
        return Answer { numbers: vec![NOWHERE, length], texts, bytes };
    }
    // Nobody waits for the answer of a request that is forgotten.
    let place = keep(id, page).and_then(|place| i64::try_from(place).ok());
    let numbers = place.map(|place| vec![place, length]).unwrap_or_default();
    Answer { numbers, texts, ..Answer::default() }
}

/// Runs [`Operation::Shell`] for the page of `path`.
fn shell(id: i64, path: &str) -> Answer {
    let nothing = || Answer { numbers: vec![0, 0], texts: vec![String::new()], ..Answer::default() };
    let Some(page) = current(path) else { return nothing() };
    let Open { bytes, encoding, encoder } = open(&page, &read(id, |received| received.headers.clone()));
    keep(id, std::rc::Rc::new(Shell(page)));
    let length = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    let texts = vec![encoding.unwrap_or_default().to_owned()];
    Answer { numbers: vec![length, encoder], texts, bytes: vec![Buffer::Outside(bytes)] }
}

/// Runs `make`, which takes long, without stopping the core.
#[cfg(target_os = "linux")]
async fn off_core(make: impl FnOnce() -> Page + Send + 'static) -> Option<Page> {
    if !rt_engine::engine::core::reactor::engine_is_ready() {
        return Some(make());
    }
    rt_runtime::spawn_blocking(make).await.ok()
}

/// Runs `make`.
#[cfg(not(target_os = "linux"))]
fn off_core(make: impl FnOnce() -> Page) -> std::future::Ready<Option<Page>> {
    std::future::ready(Some(make()))
}

/// Runs an operation that waits.
///
/// # Errors
///
/// An empty answer for one that does not wait, and when nobody could make the page.
pub async fn wait(asked: Asked) -> Ended {
    if Operation::of(&asked) != Some(Operation::Replace) {
        return Err(Answer::default());
    }
    let mut given = asked.arguments();
    let _ = given.number();
    let (path, mark, html, headers) = (given.text(), given.text(), given.text(), given.texts());
    let headers = headers.as_chunks::<2>().0.iter().map(|[name, value]| (name.clone(), value.clone())).collect();
    let page = off_core(move || made(&html, &mark, headers)).await.ok_or_else(Answer::default)?;
    replace(path, page);
    Ok(Answer::default())
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// An empty answer for one that waits.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let (id, path) = (given.number(), given.text());
    match operation {
        Some(Operation::Current) => Ok(found(id, &path, given.flag())),
        Some(Operation::Shell) => Ok(shell(id, &path)),
        _ => Err(Answer::default()),
    }
}
