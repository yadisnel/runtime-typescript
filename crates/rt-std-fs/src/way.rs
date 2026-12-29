//! How the operations of a call work: through `disk` on a core of the runtime, and through `direct` elsewhere, as in the
//! programs of the tests of the compiler, which run without the engine.

use std::future::ready;
use std::path::{Path, PathBuf};

use rt_abi::calls::Asked;
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::direct;
#[cfg(target_os = "linux")]
use crate::disk;
use crate::error::Error;
use crate::ops::WriteOptions;
use crate::watch::Event;

#[cfg(not(target_os = "linux"))]
pub(crate) use crate::direct::Positioned;
#[cfg(target_os = "linux")]
pub(crate) use crate::disk::Positioned;

/// Runs the operation that a call asks for, and ends the call.
pub(crate) fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::start(asked);
    }
    direct::start(asked);
}

/// Ends what the program left open.
pub(crate) fn stop() {
    #[cfg(target_os = "linux")]
    disk::stop();
}

/// Runs `call` where it may block.
pub(crate) async fn blocking<T: Send + 'static>(
    path: &Path,
    call: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::blocking(path, call).await;
    }
    direct::blocking(path, call)
}

/// The content of a file.
pub(crate) async fn read(path: PathBuf) -> Result<Vec<u8>, Error> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::read(path).await;
    }
    ready(crate::ops::read(&path)).await
}

/// Writes a whole file.
pub(crate) async fn write(path: PathBuf, data: Vec<u8>, how: WriteOptions) -> Result<(), Error> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::write(path, data, how).await;
    }
    ready(crate::ops::write(&path, &data, how)).await
}

/// Starts to watch a path and gives the number of the watch.
pub(crate) async fn watch(path: PathBuf, recursive: bool) -> Result<i64, Error> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::watch(path, recursive).await;
    }
    ready(direct::watch(&path, recursive)).await
}

/// The next event of a watch, or nothing when what it watched is gone.
pub(crate) async fn next_event(id: i64) -> Result<Option<Event>, Error> {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return disk::next_event(id).await;
    }
    ready(direct::next_event(id)).await
}

/// Ends a watch.
pub(crate) fn unwatch(id: i64) {
    #[cfg(target_os = "linux")]
    disk::unwatch(id);
    #[cfg(not(target_os = "linux"))]
    let _ = id;
}
