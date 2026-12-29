//! The operations without the engine: each one works in the thread that asks for it.

#[cfg(not(target_os = "linux"))]
use std::fs::File;
#[cfg(not(target_os = "linux"))]
use std::future::{Ready, ready};
use std::path::Path;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked, finish};

use crate::calls::{closed, serve};
use crate::error::Error;
use crate::watch::Event;

/// Runs the operation that a call asks for, and ends the call.
pub(crate) fn start(asked: Asked) {
    let id = asked.id;
    let ended = pin!(serve(asked)).poll(&mut Context::from_waker(Waker::noop()));
    // Nothing here waits.
    finish(id, if let Poll::Ready(ended) = ended { ended } else { Err(Answer::default()) });
}

/// Runs `call`, which could go to another thread as on a core.
pub(crate) fn blocking<T: Send + 'static>(
    _: &Path,
    call: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    call()
}

/// The events of inotify come through the engine.
pub(crate) fn watch(path: &Path, _: bool) -> Result<i64, Error> {
    const ENOSYS: i32 = if cfg!(target_os = "linux") { 38 } else { 78 };
    Err(Error::system(ENOSYS, "inotify_init1", path))
}

pub(crate) fn next_event(_: i64) -> Result<Option<Event>, Error> {
    Err(closed())
}

/// What reads and writes at any place through the engine: nothing here.
#[cfg(not(target_os = "linux"))]
#[derive(Clone)]
pub(crate) enum Positioned {}

#[cfg(not(target_os = "linux"))]
impl Positioned {
    pub(crate) fn new(_: &File, _: &Path) -> Ready<Result<Option<Self>, Error>> {
        ready(Ok(None))
    }

    pub(crate) fn read(&self, _: u64, _: usize, _: &Path) -> Ready<Result<Vec<u8>, Error>> {
        match *self {}
    }

    pub(crate) fn write(&self, _: u64, _: Vec<u8>, _: &Path) -> Ready<Result<usize, Error>> {
        match *self {}
    }
}
