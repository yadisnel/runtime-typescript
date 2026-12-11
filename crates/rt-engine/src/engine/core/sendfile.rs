//! Sending a file range on a socket (002 FR-015). With the epoll and linux-aio backends the range goes with
//! `sendfile(2)`, at most [`SENDFILE_MAX_CHUNK`] bytes per call, and a full socket waits for the reactor to report it
//! writable. With io_uring it goes through a pipe of the core with two `IORING_OP_SPLICE` requests, file to pipe and
//! pipe to socket, so a read that misses the page cache waits in the kernel's workers and not on the core.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::engine::core::coroutine::make_coroutine;
use crate::engine::core::future::{ExceptionPtr, Future, Promise, SystemError};
use crate::engine::core::internal::io_request::IoRequest;
use crate::engine::core::internal::pollable_fd::PollableFd;
use crate::engine::core::reactor::{IoCompletion, IoCompletionImpl, engine};

/// The most bytes Linux moves in one `sendfile(2)` call.
pub const SENDFILE_MAX_CHUNK: u64 = 0x7fff_f000;
/// The size asked for the core's pipe; the kernel may give less, and the size it gives is used.
const PIPE_SIZE: i32 = 1 << 20;
const EAGAIN: i32 = 11;
const EINTR: i32 = 4;
const EPIPE: i32 = 32;
const O_CLOEXEC: i32 = 0o2_000_000;
const F_SETPIPE_SZ: i32 = 1031;
const F_GETPIPE_SZ: i32 = 1032;

/// Set when the reactors run on io_uring; read by [`sendfile`] to choose how to send.
pub static USES_IO_URING: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn sendfile(out_fd: i32, in_fd: i32, offset: *mut i64, count: usize) -> isize;
    fn pipe2(fds: *mut i32, flags: i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
}

/// The core's pipe: its read end, its write end and its capacity.
#[derive(Clone, Copy)]
struct Pipe {
    read: i32,
    write: i32,
    capacity: u32,
}

thread_local! {
    static PIPE: RefCell<Option<Pipe>> = const { RefCell::new(None) };
}

/// The core's pipe, made on first use.
fn core_pipe() -> Result<Pipe, ExceptionPtr> {
    if let Some(pipe) = PIPE.with(|p| *p.borrow()) {
        return Ok(pipe);
    }
    let mut fds = [0i32; 2];
    // SAFETY: `fds` has room for the two descriptors.
    if unsafe { pipe2(fds.as_mut_ptr(), O_CLOEXEC) } != 0 {
        return Err(ExceptionPtr::new(SystemError::new(
            std::io::Error::last_os_error().raw_os_error().unwrap_or(0),
            "pipe2",
        )));
    }
    // A larger pipe moves more per request; when the kernel refuses, the default size is kept.
    // SAFETY: plain calls on the descriptors just made.
    let capacity = unsafe {
        fcntl(fds[1], F_SETPIPE_SZ, PIPE_SIZE);
        fcntl(fds[1], F_GETPIPE_SZ)
    };
    let pipe = Pipe {
        read: fds[0],
        write: fds[1],
        capacity: u32::try_from(capacity).unwrap_or(4096).max(4096),
    };
    PIPE.with(|p| *p.borrow_mut() = Some(pipe));
    Ok(pipe)
}

/// Closes the core's pipe, which a failed send may have left with bytes in it; the next send makes a new one.
fn discard_pipe() {
    if let Some(pipe) = PIPE.with(|p| p.borrow_mut().take()) {
        // SAFETY: the descriptors belong to the pipe, which no request uses any more.
        unsafe {
            close(pipe.read);
            close(pipe.write);
        }
    }
}

/// The completion of a splice request.
#[repr(C)]
struct SpliceCompletion {
    base: IoCompletion,
    result: Promise<usize>,
}

// SAFETY: `#[repr(C)]` with the `IoCompletion` built for `Self` at offset 0.
unsafe impl IoCompletionImpl for SpliceCompletion {
    unsafe fn complete(this: *mut Self, res: usize) {
        // SAFETY: the trait's contract: `this` is live and no reference to it is live.
        let mut me = unsafe { Box::from_raw(this) };
        me.result.set_value(res);
    }

    unsafe fn set_exception(this: *mut Self, eptr: ExceptionPtr) {
        // SAFETY: as above.
        let mut me = unsafe { Box::from_raw(this) };
        me.result.set_exception(eptr);
    }
}

/// Submits a splice of up to `len` bytes from `fd_in` at `off_in` (-1 for a pipe) to `fd_out`.
fn submit_splice(fd_in: i32, off_in: i64, fd_out: i32, len: u32) -> Future<usize> {
    let mut desc = Box::new(SpliceCompletion {
        base: IoCompletion::new::<SpliceCompletion>(),
        result: Promise::new(),
    });
    let future = desc.result.get_future();
    // SAFETY: on a reactor thread; the sink is reached for this call only, and the released completion is the live
    // completion of the request, queued nowhere else.
    unsafe {
        (*std::ptr::addr_of_mut!((*engine())._io_sink)).submit(
            Box::into_raw(desc).cast::<IoCompletion>(),
            IoRequest::make_splice(fd_in, off_in, fd_out, len, 0),
        );
    }
    future
}

/// The `errno` of an engine error, if it carries one.
fn error_code(e: &ExceptionPtr) -> Option<i32> {
    e.downcast_ref::<SystemError>().map(SystemError::code)
}

/// Sends with `sendfile(2)`, waiting for the socket when it is full.
async fn by_sendfile(
    mut socket: PollableFd,
    file: i32,
    offset: u64,
    len: u64,
) -> Result<u64, ExceptionPtr> {
    let out = socket.get_file_desc().get();
    let mut position = i64::try_from(offset)
        .map_err(|_| ExceptionPtr::new(SystemError::new(22, "sendfile offset")))?;
    let mut sent = 0u64;
    while sent < len {
        let chunk = (len - sent).min(SENDFILE_MAX_CHUNK) as usize;
        // SAFETY: both descriptors are open for the call; `position` is a live offset.
        let r = unsafe { sendfile(out, file, &raw mut position, chunk) };
        if r > 0 {
            sent += r as u64;
            continue;
        }
        if r == 0 {
            break; // the file ends before the range
        }
        match std::io::Error::last_os_error().raw_os_error().unwrap_or(0) {
            EAGAIN => socket.writeable().await?,
            EINTR => {}
            code => return Err(ExceptionPtr::new(SystemError::new(code, "sendfile"))),
        }
    }
    Ok(sent)
}

/// Moves the `filled` bytes in the pipe to the socket; returns the bytes moved.
async fn drain_pipe(
    socket: &mut PollableFd,
    pipe: Pipe,
    filled: usize,
) -> Result<u64, ExceptionPtr> {
    let out = socket.get_file_desc().get();
    let mut left = filled;
    while left > 0 {
        let chunk = u32::try_from(left).unwrap_or(u32::MAX);
        match submit_splice(pipe.read, -1, out, chunk).await {
            Ok(0) => return Err(ExceptionPtr::new(SystemError::new(EPIPE, "splice"))),
            Ok(n) => left -= n,
            Err(e) if error_code(&e) == Some(EAGAIN) => socket.writeable().await?,
            Err(e) => return Err(e),
        }
    }
    Ok(filled as u64)
}

/// Sends through the core's pipe with io_uring splices.
async fn by_splice(
    mut socket: PollableFd,
    file: i32,
    offset: u64,
    len: u64,
) -> Result<u64, ExceptionPtr> {
    let pipe = core_pipe()?;
    let mut sent = 0u64;
    while sent < len {
        let chunk =
            u32::try_from((len - sent).min(u64::from(pipe.capacity))).unwrap_or(pipe.capacity);
        let position = i64::try_from(offset + sent)
            .map_err(|_| ExceptionPtr::new(SystemError::new(22, "splice offset")))?;
        let moved = match submit_splice(file, position, pipe.write, chunk).await {
            Ok(0) => break, // the file ends before the range
            Ok(filled) => drain_pipe(&mut socket, pipe, filled).await,
            Err(e) => Err(e),
        };
        match moved {
            Ok(n) => sent += n,
            Err(e) => {
                discard_pipe();
                return Err(e);
            }
        }
    }
    Ok(sent)
}

/// Sends `len` bytes of `file` from `offset` on `socket` and returns the bytes sent, fewer when the file ends first.
/// `file` stays open until the future resolves.
///
/// Must be called on a reactor thread.
pub fn sendfile_on(socket: PollableFd, file: i32, offset: u64, len: u64) -> Future<u64> {
    if USES_IO_URING.load(Ordering::Relaxed) {
        make_coroutine(by_splice(socket, file, offset, len))
    } else {
        make_coroutine(by_sendfile(socket, file, offset, len))
    }
}
