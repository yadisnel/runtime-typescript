//! The operations as futures of a core (FR-002). The bytes of whole files go through the engine when its backend is
//! `io_uring`; with the others, and for the calls that `io_uring` does not have, a thread of the blocking pool works.

use std::fs::File;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rt_engine::engine::core::cached_file::CachedFile;
use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_runtime::spawn_blocking;

use crate::error::Error;
use crate::ops::{self, WriteOptions, check};
use crate::write::Writing;

/// How many bytes each request to the engine moves.
const BLOCK: usize = 128 * 1024;
/// `ENOMEM`.
const NO_MEMORY: i32 = 12;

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
    let mut file = File::open(path).map_err(Error::of("read", path))?;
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
        let file = writing.file.try_clone().map_err(Error::of("open", &name))?;
        let regular = file.metadata().map_err(Error::of("open", &name))?.is_file();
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
