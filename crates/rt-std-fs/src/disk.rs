//! The operations as futures of a core (FR-002), on Linux. The bytes of whole files go through the engine when its backend is
//! `io_uring`; with the others, and for the calls that `io_uring` does not have, a thread of the blocking pool works.

use std::cell::RefCell;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rt_abi::calls::Asked;
use rt_engine::engine::core::cached_file::CachedFile;
use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_engine::engine::core::reactor::engine_is_ready;
use rt_runtime::spawn_blocking;

use crate::calls::{closed, serve};
use crate::error::Error;
use crate::ops::{self, WriteOptions, check};
use crate::table::Table;
use crate::watch::Event;
use crate::watching::Watching;
use crate::write::Writing;

/// How many bytes each request to the engine moves.
const BLOCK: usize = 128 * 1024;
/// `ENOMEM`.
const NO_MEMORY: i32 = 12;

thread_local! {
    /// The watches of the program in this core. One whose next event is awaited is not here.
    static WATCHES: RefCell<Table<Watching>> = RefCell::default();
}

/// Runs the operation that a call asks for, in a task of the core.
pub(crate) fn start(asked: Asked) {
    rt_runtime::calls::run(asked.id, serve(asked));
}

/// Ends the watches of the core.
pub(crate) fn stop() {
    drop(WATCHES.take());
}

/// Starts to watch a path and gives the number of the watch.
pub(crate) async fn watch(path: PathBuf, recursive: bool) -> Result<i64, Error> {
    let watching = Watching::start(path, recursive).await?;
    Ok(WATCHES.with_borrow_mut(|watches| watches.add(watching)))
}

/// The next event of a watch, or nothing when what it watched is gone.
pub(crate) async fn next_event(id: i64) -> Result<Option<Event>, Error> {
    let mut watching = WATCHES.with_borrow_mut(|watches| watches.take(id)).ok_or_else(closed)?;
    let event = watching.next().await.transpose();
    WATCHES.with_borrow_mut(|watches| watches.put_back(id, watching));
    event
}

/// Ends a watch.
pub(crate) fn unwatch(id: i64) {
    drop(WATCHES.with_borrow_mut(|watches| watches.take(id)));
}

/// A regular file that the engine reads and writes at any place; nothing with a backend that would stop the core.
#[derive(Clone)]
pub(crate) struct Positioned(CachedFile);

impl Positioned {
    pub(crate) async fn new(file: &File, path: &Path) -> Result<Option<Self>, Error> {
        if !engine_is_ready() || !CachedFile::supported() {
            return Ok(None);
        }
        let file = file.try_clone().map_err(Error::of("fcntl", path))?;
        CachedFile::new(file).await.map(|file| Some(Self(file))).map_err(engine_error("fstat", path))
    }

    /// Up to `length` bytes from `at` on; fewer at the end of the file.
    pub(crate) async fn read(&self, at: u64, length: usize, path: &Path) -> Result<Vec<u8>, Error> {
        let part = self.0.read(at, length).await.map_err(engine_error("pread", path))?;
        Ok(part.as_slice().to_vec())
    }

    /// Writes the bytes at `at` and gives how many it wrote.
    pub(crate) async fn write(&self, at: u64, data: Vec<u8>, path: &Path) -> Result<usize, Error> {
        let range = 0..data.len();
        self.0.write(at, &Arc::new(data), range).await.map_err(engine_error("pwrite", path))
    }
}

/// Runs `call`, one of the functions of this crate, on the blocking pool.
///
/// # Errors
///
/// The error of the call, or an `EAGAIN` of `path` when this core already has all the calls it may have in the pool.
pub async fn blocking<T: Send + 'static>(
    path: &Path,
    call: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    spawn_blocking(call).await.unwrap_or_else(|e| Err(Error::of_pool(&e, path)))
}

/// The error of the engine in `syscall`.
fn engine_error(syscall: &'static str, path: &Path) -> impl FnOnce(ExceptionPtr) -> Error {
    move |e| {
        let errno = e.downcast_ref::<SystemError>().map_or(0, SystemError::code);
        Error::system(errno, syscall, path)
    }
}

/// The content of a file, as [`ops::read`].
///
/// # Errors
///
/// Those of [`ops::read`] and [`blocking`].
pub async fn read(path: PathBuf) -> Result<Vec<u8>, Error> {
    if !CachedFile::supported() {
        return blocking(&path.clone(), move || ops::read(&path)).await;
    }
    let name = path.clone();
    let opened = blocking(&path, move || open(&name)).await?;
    let (file, size) = match opened {
        Opened::Regular(file, size) => (file, size),
        Opened::Read(data) => return Ok(data),
    };
    let file = CachedFile::new(file).await.map_err(engine_error("read", &path))?;
    let mut data = Vec::new();
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    data.try_reserve_exact(size).map_err(|_| Error::system(NO_MEMORY, "read", &path))?;
    loop {
        let offset = u64::try_from(data.len()).unwrap_or(u64::MAX);
        let part = file.read(offset, BLOCK).await.map_err(engine_error("read", &path))?;
        // The size may have changed since the file was opened, so only the end of the file ends the read.
        if part.as_slice().is_empty() {
            return Ok(data);
        }
        data.try_reserve(part.as_slice().len()).map_err(|_| Error::system(NO_MEMORY, "read", &path))?;
        data.extend_from_slice(part.as_slice());
    }
}

/// A file to read.
enum Opened {
    /// A regular file and its size.
    Regular(File, u64),
    /// The content of a pipe or a device, which has no offsets for the engine.
    Read(Vec<u8>),
}

fn open(path: &Path) -> Result<Opened, Error> {
    check(path)?;
    let mut file = File::open(path).map_err(Error::of("openat", path))?;
    let info = file.metadata().map_err(Error::of("read", path))?;
    if info.is_file() {
        return Ok(Opened::Regular(file, info.size()));
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(Error::of("read", path))?;
    Ok(Opened::Read(data))
}

/// Writes a file, as [`ops::write`].
///
/// # Errors
///
/// Those of [`ops::write`] and [`blocking`].
pub async fn write(path: PathBuf, data: Vec<u8>, how: WriteOptions) -> Result<(), Error> {
    if !CachedFile::supported() {
        return blocking(&path.clone(), move || ops::write(&path, &data, how)).await;
    }
    let name = path.clone();
    let started = blocking(&path, move || {
        let writing = Writing::start(&name, how)?;
        let file = writing.file.try_clone().map_err(Error::of("openat", &name))?;
        let regular = file.metadata().map_err(Error::of("openat", &name))?.is_file();
        Ok((writing, file, regular))
    });
    let (writing, file, regular) = started.await?;
    let data = Arc::new(data);
    if !regular {
        return blocking(&path, move || writing.all(&data)).await;
    }
    if let Err(e) = fill(file, &data, &path).await {
        // Dropping the write removes its temporary file, which may block.
        return blocking(&path, move || {
            drop(writing);
            Err(e)
        })
        .await;
    }
    blocking(&path, move || writing.finish()).await
}

async fn fill(file: File, data: &Arc<Vec<u8>>, path: &Path) -> Result<(), Error> {
    let file = CachedFile::new(file).await.map_err(engine_error("write", path))?;
    let mut done = 0;
    while done < data.len() {
        let range = done..data.len().min(done + BLOCK);
        let offset = u64::try_from(done).unwrap_or(u64::MAX);
        done += file.write(offset, data, range).await.map_err(engine_error("write", path))?;
    }
    Ok(())
}
