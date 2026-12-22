//! Files read and written through the page cache of the kernel.
//!
//! [`File`] is for direct I/O and leaves the alignment and the lifetime of the buffers to its caller. A [`CachedFile`] has
//! no alignment and keeps its buffers until the kernel ends with them, so its functions are safe. Only a backend that
//! does buffered I/O without stopping the reactor gives one: with the others the caller uses a thread.

use std::ops::Range;
use std::os::fd::IntoRawFd;
use std::sync::Arc;

use crate::engine::core::file::{File, FileOpenOptions, make_file_impl};
use crate::engine::core::file_types::OpenFlags;
use crate::engine::core::future::{
    ExceptionPtr, Future, SystemError, make_exception_future, make_ready_future,
};
use crate::engine::core::posix::Stat;
use crate::engine::core::reactor::engine;
use crate::engine::core::reactor_backend::errno;
use crate::engine::core::temporary_buffer::TemporaryBuffer;

unsafe extern "C" {
    fn fstat(fd: i32, buf: *mut Stat) -> i32;
}

/// A file of this core opened without `O_DIRECT`.
#[derive(Clone)]
pub struct CachedFile(File);

impl CachedFile {
    /// Whether the backend of this core reads and writes the page cache without stopping the reactor.
    pub fn supported() -> bool {
        // SAFETY: on this shard's reactor thread; the reactor is reached for this call only (see `engine()`).
        unsafe { (*engine()).backend() }.do_blocking_io()
    }

    /// The regular file `file`, which was opened without `O_DIRECT`.
    ///
    /// # Errors
    /// The system error of `fstat`.
    pub fn new(file: std::fs::File) -> Future<CachedFile> {
        use std::os::fd::AsRawFd;
        // SAFETY: `Stat` is plain data; fstat fills it.
        let mut st: Stat = unsafe { std::mem::zeroed() };
        // SAFETY: `st` is a valid, writable `Stat` and the descriptor is open.
        if unsafe { fstat(file.as_raw_fd(), &mut st) } == -1 {
            return make_exception_future(ExceptionPtr::from(SystemError::new(errno(), "fstat")));
        }
        // The size of the file is not tracked: its offsets come from the caller.
        let options = FileOpenOptions { append_is_unlikely: true, ..Default::default() };
        make_file_impl(file.into_raw_fd(), options, OpenFlags::RW.bits(), st)
            .then(|made| make_ready_future(CachedFile(File::from_impl(made))))
    }

    /// Reads up to `len` bytes at `offset`; fewer only at the end of the file.
    ///
    /// # Errors
    /// The system error of the read.
    pub fn read(&self, offset: u64, len: usize) -> Future<TemporaryBuffer<u8>> {
        let mut file = self.0.clone();
        // SAFETY: there is no intent, and the continuation keeps the file until the read ends.
        let read = unsafe { file.dma_read_bulk::<u8>(offset, len, std::ptr::null_mut()) };
        // The buffer starts at `offset` and may go on after `len`, up to the alignment of direct I/O.
        read.then(move |mut data| {
            let _file = file;
            if data.size() > len {
                data.trim(len);
            }
            make_ready_future(data)
        })
    }

    /// Writes the bytes `range` of `data` at `offset`, or at the end of a file opened with `O_APPEND`, and resolves with
    /// how many were written.
    ///
    /// # Errors
    /// The system error of the write.
    ///
    /// # Panics
    /// If `range` is not inside `data`.
    pub fn write(&self, offset: u64, data: &Arc<Vec<u8>>, range: Range<usize>) -> Future<usize> {
        let (mut file, data) = (self.0.clone(), Arc::clone(data));
        let part = &data[range];
        // SAFETY: there is no intent. The continuation keeps the file and the bytes until the write ends, and nobody
        // changes them: the vector is shared.
        let write = unsafe {
            file.dma_write::<u8>(offset, part.as_ptr(), part.len(), std::ptr::null_mut())
        };
        write.then_wrapped(move |done| {
            let _kept = (file, data);
            done
        })
    }
}
