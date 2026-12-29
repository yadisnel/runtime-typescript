//! The files that a program opens (FR-001). A read or a write with a position goes through the engine when it can, and one
//! without it moves the cursor of the file, in the blocking pool.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
}

/// An open file. The operations that run keep it open after the program closes it.
#[derive(Clone)]
pub(crate) struct Handle {
    file: Arc<File>,
    path: Arc<Path>,
    positioned: Option<Positioned>,
}

impl Handle {
    pub(crate) async fn open(path: PathBuf, how: OpenHow, mode: Option<u32>) -> Result<Self, Error> {
        let name = path.clone();
        let (file, is_regular) = blocking(&path, move || {
            check(&name)?;
            let file = how.options(mode).open(&name).map_err(Error::of("openat", &name))?;
            let is_regular = file.metadata().map_err(Error::of("fstat", &name))?.is_file();
            Ok((file, is_regular))
        })
        .await?;
        let positioned = if is_regular { Positioned::new(&file, &path).await? } else { None };
        Ok(Self { file: Arc::new(file), path: path.into(), positioned })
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
        let read = move |mut file: &File| {
            let mut data = vec![0; length];
            let count = match at {
                Some(at) => file.read_at(&mut data, at),
                None => file.read(&mut data),
            }?;
            data.truncate(count);
            Ok(data)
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
        let write = move |mut file: &File| match at {
            Some(at) => file.write_all_at(&data, at),
            None => file.write_all(&data),
        };
        self.with(if at.is_some() { "pwrite" } else { "write" }, write).await.map(|()| length)
    }

    /// The bytes from the cursor to the end.
    pub(crate) async fn read_all(&self) -> Result<Vec<u8>, Error> {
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
