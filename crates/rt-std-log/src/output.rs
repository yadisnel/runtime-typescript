//! Where the entries go: a standard output, or a file that is replaced when it is large (FR-006).

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::ring::Batch;

/// How long a write waits when a pipe that does not block is full.
const FULL_PIPE: Duration = Duration::from_millis(1);

/// When a file is replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotation {
    /// The most bytes of a file. An entry with more has a file of its own.
    pub max_bytes: u64,
    /// How many of the files that were replaced stay: `app.log.1` is the last one.
    pub keep: u32,
}

/// Where the entries go.
#[derive(Debug)]
pub enum Output {
    /// The standard output of the process.
    Stdout,
    /// Its standard error.
    Stderr,
    /// A file.
    File(LogFile),
}

/// A file of entries, open at its end.
#[derive(Debug)]
pub struct LogFile {
    path: PathBuf,
    file: File,
    size: u64,
    rotation: Option<Rotation>,
}

fn open(path: &Path) -> io::Result<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata()?.len();
    Ok((file, size))
}

/// The path of the file that was replaced `turns` times.
fn older(path: &Path, turns: u32) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(format!(".{turns}"));
    name.into()
}

/// The result of a step over a file that may not be there.
fn unless_missing(result: io::Result<()>) -> io::Result<()> {
    result.or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })
}

fn write(to: &mut dyn Write, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        match to.write(bytes) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(count) => bytes = &bytes[count..],
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(FULL_PIPE),
            Err(error) => return Err(error),
        }
    }
    to.flush()
}

impl LogFile {
    /// Opens the file at `path`, or makes it.
    ///
    /// # Errors
    ///
    /// Those of the system.
    pub fn open(path: &Path, rotation: Option<Rotation>) -> io::Result<Self> {
        let (file, size) = open(path)?;
        Ok(Self { path: path.to_owned(), file, size, rotation })
    }

    fn write(&mut self, batch: &Batch) -> io::Result<()> {
        let Some(rotation) = self.rotation else { return self.append(&batch.bytes) };
        let (mut from, mut to) = (0, 0);
        for &end in &batch.ends {
            let is_first = self.size == 0 && from == to;
            if !is_first && self.size + (end - from) as u64 > rotation.max_bytes {
                self.append(&batch.bytes[from..to])?;
                self.rotate(rotation.keep)?;
                from = to;
            }
            to = end;
        }
        self.append(&batch.bytes[from..to])
    }

    fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        write(&mut self.file, bytes)?;
        self.size += bytes.len() as u64;
        Ok(())
    }

    /// Starts a new file, and gives each of the older ones the next number.
    fn rotate(&mut self, keep: u32) -> io::Result<()> {
        if keep == 0 {
            unless_missing(fs::remove_file(&self.path))?;
        } else {
            for turns in (1..keep).rev() {
                unless_missing(fs::rename(older(&self.path, turns), older(&self.path, turns + 1)))?;
            }
            unless_missing(fs::rename(&self.path, older(&self.path, 1)))?;
        }
        (self.file, self.size) = open(&self.path)?;
        Ok(())
    }
}

impl Output {
    /// Writes the entries of `batch`.
    ///
    /// # Errors
    ///
    /// Those of the system.
    pub fn write(&mut self, batch: &Batch) -> io::Result<()> {
        match self {
            Self::Stdout => write(&mut io::stdout().lock(), &batch.bytes),
            Self::Stderr => write(&mut io::stderr().lock(), &batch.bytes),
            Self::File(file) => file.write(batch),
        }
    }
}
