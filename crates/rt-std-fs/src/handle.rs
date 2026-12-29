//! The files that a program opens (FR-001). A read or a write with a position goes through the engine when it can, and one
//! without it moves the cursor of the file, in the blocking pool. Those of a file with direct I/O go all through the pool.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::buffer::{self, Buffer};
use crate::error::Error;
use crate::ops::{Info, check};
use crate::way::{Positioned, blocking};

/// The permissions of a new file, before the mask of the process.
const NEW_FILE: u32 = 0o666;
/// The most bytes that a read asks the system for: a program may give a buffer larger than the file.
const MOST: usize = 1 << 30;

/// How a file is opened, by the bits that `std/fs/handle.ts` gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OpenHow(i64);

impl OpenHow {
    const READ: i64 = 1;
    const WRITE: i64 = 2;
    const APPEND: i64 = 4;
    const CREATE: i64 = 8;
    const EMPTY: i64 = 16;
    const NEW: i64 = 32;
    const DIRECT: i64 = 64;

    pub(crate) fn from_bits(bits: i64) -> Self {
        Self(bits)
    }

    fn has(self, bit: i64) -> bool {
        self.0 & bit != 0
    }

    fn options(self, mode: Option<u32>) -> OpenOptions {
        let mut options = OpenOptions::new();
        options
            .read(self.has(Self::READ))
            .write(self.has(Self::WRITE))
            .append(self.has(Self::APPEND))
            .create(self.has(Self::CREATE))
            .truncate(self.has(Self::EMPTY))
            .create_new(self.has(Self::NEW))
            .mode(mode.unwrap_or(NEW_FILE));
        options
    }

    fn open(self, path: &Path, mode: Option<u32>) -> std::io::Result<File> {
        let mut options = self.options(mode);
        if self.has(Self::DIRECT) {
            ask_for_direct(&mut options)?;
        }
        options.open(path)
    }
}

#[cfg(target_os = "linux")]
fn ask_for_direct(options: &mut OpenOptions) -> std::io::Result<()> {
    options.custom_flags(rt_engine::engine::core::internal::linux_abi::O_DIRECT);
    Ok(())
}

/// The other systems, where only the tests run, have no `O_DIRECT`: the error is the one of a file system without it.
#[cfg(not(target_os = "linux"))]
fn ask_for_direct(_: &mut OpenOptions) -> std::io::Result<()> {
    const EINVAL: i32 = 22;
    Err(std::io::Error::from_raw_os_error(EINVAL))
}

/// An open file. The operations that run keep it open after the program closes it.
#[derive(Clone)]
pub(crate) struct Handle {
    file: Arc<File>,
    path: Arc<Path>,
    positioned: Option<Positioned>,
    /// Whether the memory of its reads and writes must be aligned.
    is_direct: bool,
}

impl Handle {
    pub(crate) async fn open(path: PathBuf, how: OpenHow, mode: Option<u32>) -> Result<Self, Error> {
        let name = path.clone();
        let (file, is_regular) = blocking(&path, move || {
            check(&name)?;
            let file = how.open(&name, mode).map_err(Error::of("openat", &name))?;
            let is_regular = file.metadata().map_err(Error::of("fstat", &name))?.is_file();
            Ok((file, is_regular))
        })
        .await?;
        let is_direct = how.has(OpenHow::DIRECT);
        let positioned = if is_regular && !is_direct { Positioned::new(&file, &path).await? } else { None };
        Ok(Self { file: Arc::new(file), path: path.into(), positioned, is_direct })
    }

    /// Runs `call` with the file where it may block.
    async fn with<T: Send + 'static>(
        &self,
        syscall: &'static str,
        call: impl FnOnce(&File) -> std::io::Result<T> + Send + 'static,
    ) -> Result<T, Error> {
        let (file, path) = (Arc::clone(&self.file), Arc::clone(&self.path));
        blocking(&self.path, move || call(&file).map_err(Error::of(syscall, &path))).await
    }

    /// Up to `length` bytes, from `at` on or from the cursor; none at the end of the file.
    pub(crate) async fn read(&self, length: usize, at: Option<u64>) -> Result<Vec<u8>, Error> {
        let length = length.min(MOST);
        if let (Some(file), Some(at)) = (&self.positioned, at) {
            return file.read(at, length, &self.path).await;
        }
        let is_direct = self.is_direct;
        let read = move |mut file: &File| {
            let mut data = Buffer::new(length, is_direct);
            let count = match at {
                Some(at) => file.read_at(data.as_mut_slice(), at),
                None => file.read(data.as_mut_slice()),
            }?;
            Ok(data.into_vec(count))
        };
        self.with(if at.is_some() { "pread" } else { "read" }, read).await
    }

    /// Writes all the bytes, from `at` on or from the cursor, and gives how many they are.
    pub(crate) async fn write(&self, data: Vec<u8>, at: Option<u64>) -> Result<usize, Error> {
        let length = data.len();
        let mut done = 0;
        if let (Some(file), Some(at)) = (&self.positioned, at) {
            let mut rest = data;
            while !rest.is_empty() {
                let from = at.saturating_add(u64::try_from(done).unwrap_or(u64::MAX));
                let written = file.write(from, rest.clone(), &self.path).await?;
                done += written;
                rest.drain(..written);
            }
            return Ok(length);
        }
        let data = if self.is_direct { Buffer::aligned_copy(&data) } else { Buffer::from(data) };
        let write = move |mut file: &File| match at {
            Some(at) => file.write_all_at(data.as_slice(), at),
            None => file.write_all(data.as_slice()),
        };
        self.with(if at.is_some() { "pwrite" } else { "write" }, write).await.map(|()| length)
    }

    /// The bytes from the cursor to the end.
    pub(crate) async fn read_all(&self) -> Result<Vec<u8>, Error> {
        if self.is_direct {
            return self.with("read", |file| buffer::read_direct(file)).await;
        }
        let read = |mut file: &File| {
            let mut data = Vec::new();
            file.read_to_end(&mut data).map(|_| data)
        };
        self.with("read", read).await
    }

    pub(crate) async fn info(&self) -> Result<Info, Error> {
        self.with("fstat", |file| file.metadata().map(Info::from)).await
    }

    pub(crate) async fn truncate(&self, length: u64) -> Result<(), Error> {
        self.with("ftruncate", move |file| file.set_len(length)).await
    }

    /// Waits until the bytes are on the disk.
    pub(crate) async fn sync(&self) -> Result<(), Error> {
        self.with("fdatasync", File::sync_data).await
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "handle_linux_tests.rs"]
mod linux_tests;
