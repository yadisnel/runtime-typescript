//! Descriptors sent and received over a Unix socket with `SCM_RIGHTS`, for the handover of listeners between two
//! processes. A message is one `sendmsg(2)` with a body and up to [`MAX_FDS`] descriptors; the receiver
//! gets the descriptors with `MSG_CMSG_CLOEXEC`. The calls block: the handover runs at startup and shutdown, on a
//! thread of its own.
//!
//! [`take_activated_fds`] takes the descriptors that systemd's socket activation passes.
//!
//! `struct msghdr` and `struct cmsghdr` are declared here with the layout of 64-bit Linux, which glibc and musl share
//! (musl's padding fields sit where glibc keeps the high half of the same 64-bit lengths, which stay below 2^32 here).

use std::ffi::{c_int, c_void};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

/// The most descriptors one message carries.
pub const MAX_FDS: usize = 64;

const SOL_SOCKET: c_int = 1;
const SCM_RIGHTS: c_int = 1;
const SO_PEERCRED: c_int = 17;
/// The user that may do anything, also take a descriptor of another process without asking for it.
const ROOT: u32 = 0;
const MSG_CTRUNC: c_int = 0x8;
const MSG_CMSG_CLOEXEC: c_int = 0x4000_0000;
const MSG_NOSIGNAL: c_int = 0x4000;

#[repr(C)]
struct Iovec {
    base: *mut c_void,
    len: usize,
}

#[repr(C)]
struct Msghdr {
    name: *mut c_void,
    namelen: u32,
    iov: *mut Iovec,
    iovlen: usize,
    control: *mut c_void,
    controllen: usize,
    flags: c_int,
}

#[repr(C)]
struct Cmsghdr {
    len: usize,
    level: c_int,
    kind: c_int,
}

/// `struct ucred`: who was at the other end of a Unix socket when it connected.
#[repr(C)]
#[derive(Default)]
struct Ucred {
    pid: c_int,
    uid: u32,
    gid: u32,
}

unsafe extern "C" {
    safe fn geteuid() -> u32;
    fn getsockopt(
        fd: c_int,
        level: c_int,
        name: c_int,
        value: *mut c_void,
        length: *mut u32,
    ) -> c_int;
    fn sendmsg(fd: c_int, msg: *const Msghdr, flags: c_int) -> isize;
    fn recvmsg(fd: c_int, msg: *mut Msghdr, flags: c_int) -> isize;
}

/// `CMSG_LEN(bytes)`: the header and `bytes` of data.
const fn cmsg_len(bytes: usize) -> usize {
    size_of::<Cmsghdr>() + bytes
}

/// `CMSG_SPACE(bytes)` in 8-byte words, so that the buffer is aligned for the header.
const fn cmsg_words(bytes: usize) -> usize {
    cmsg_len(bytes).div_ceil(8)
}

/// The user of the process at the other end of a connected Unix socket, which the kernel says and the peer cannot change.
///
/// # Errors
///
/// The error of `getsockopt`.
pub fn peer_user(socket: &impl AsFd) -> io::Result<u32> {
    let mut peer = Ucred::default();
    let mut length = size_of::<Ucred>() as u32;
    // SAFETY: `peer` and `length` are live and writable for the call, and `length` is the size of `peer`.
    let result = unsafe {
        getsockopt(
            socket.as_fd().as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            (&raw mut peer).cast(),
            &raw mut length,
        )
    };
    if result == 0 { Ok(peer.uid) } else { Err(io::Error::last_os_error()) }
}

/// Whether a process of `user` may have the descriptors of this one: one of the same user, or of root.
#[must_use]
pub fn may_take(user: u32) -> bool {
    user == geteuid() || user == ROOT
}

/// Sends `body` and `fds` over `socket` in one message.
///
/// # Errors
///
/// An empty body, more than [`MAX_FDS`] descriptors, or the error of `sendmsg`, including a short send.
pub fn send_fds(socket: &impl AsFd, body: &[u8], fds: &[BorrowedFd<'_>]) -> io::Result<()> {
    if body.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a message with descriptors needs a body",
        ));
    }
    if fds.len() > MAX_FDS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("more than {MAX_FDS} descriptors"),
        ));
    }
    let raw: Vec<c_int> = fds.iter().map(AsRawFd::as_raw_fd).collect();
    let data = size_of_val(raw.as_slice());
    let mut control = vec![0u64; cmsg_words(data)];
    let mut iov = Iovec { base: body.as_ptr().cast_mut().cast(), len: body.len() };
    let mut msg = Msghdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &raw mut iov,
        iovlen: 1,
        control: std::ptr::null_mut(),
        controllen: 0,
        flags: 0,
    };
    if !raw.is_empty() {
        let header = control.as_mut_ptr().cast::<Cmsghdr>();
        // SAFETY: `control` is 8-byte aligned and holds a header and `data` bytes after it.
        unsafe {
            header.write(Cmsghdr { len: cmsg_len(data), level: SOL_SOCKET, kind: SCM_RIGHTS });
            std::ptr::copy_nonoverlapping(raw.as_ptr(), header.add(1).cast::<c_int>(), raw.len());
        }
        msg.control = control.as_mut_ptr().cast();
        msg.controllen = size_of_val(control.as_slice());
    }
    // SAFETY: `msg` points to the body, the iovec and the control buffer, all live for the call.
    let sent = unsafe { sendmsg(socket.as_fd().as_raw_fd(), &raw const msg, MSG_NOSIGNAL) };
    match usize::try_from(sent) {
        Ok(n) if n == body.len() => Ok(()),
        Ok(n) => Err(io::Error::new(
            io::ErrorKind::WriteZero,
            format!("sent {n} of {} bytes", body.len()),
        )),
        Err(_) => Err(io::Error::last_os_error()),
    }
}

/// Receives one message of at most `max_body` bytes and `max_fds` descriptors from `socket`. A peer that closed gives
/// an empty body and no descriptor.
///
/// # Errors
///
/// The error of `recvmsg`, or a message with more descriptors than `max_fds` (none of them is kept).
pub fn recv_fds(
    socket: &impl AsFd,
    max_body: usize,
    max_fds: usize,
) -> io::Result<(Vec<u8>, Vec<OwnedFd>)> {
    let mut body = vec![0u8; max_body];
    let mut control = vec![0u64; cmsg_words(max_fds * size_of::<c_int>())];
    let mut iov = Iovec { base: body.as_mut_ptr().cast(), len: body.len() };
    let mut msg = Msghdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &raw mut iov,
        iovlen: 1,
        control: control.as_mut_ptr().cast(),
        controllen: size_of_val(control.as_slice()),
        flags: 0,
    };
    // SAFETY: `msg` points to the body, the iovec and the control buffer, all live and writable for the call.
    let received = unsafe { recvmsg(socket.as_fd().as_raw_fd(), &raw mut msg, MSG_CMSG_CLOEXEC) };
    let Ok(length) = usize::try_from(received) else {
        return Err(io::Error::last_os_error());
    };
    body.truncate(length);
    let mut fds = Vec::new();
    if msg.controllen >= size_of::<Cmsghdr>() {
        let header = control.as_ptr().cast::<Cmsghdr>();
        // SAFETY: the kernel wrote a header at the start of the control buffer.
        let header_value = unsafe { header.read() };
        if header_value.level == SOL_SOCKET && header_value.kind == SCM_RIGHTS {
            let count = (header_value.len - size_of::<Cmsghdr>()) / size_of::<c_int>();
            // SAFETY: the kernel wrote `count` descriptors after the header.
            let raw = unsafe { std::slice::from_raw_parts(header.add(1).cast::<c_int>(), count) };
            // SAFETY: each descriptor was just installed in this process and belongs to nobody else.
            fds.extend(raw.iter().map(|&fd| unsafe { OwnedFd::from_raw_fd(fd) }));
        }
    }
    // The control buffer is rounded up to 8 bytes, so it may hold more than `max_fds`.
    if msg.flags & MSG_CTRUNC != 0 || fds.len() > max_fds {
        // The descriptors that fit are closed with `fds`.
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("more than {max_fds} descriptors"),
        ));
    }
    Ok((body, fds))
}

/// The first descriptor that socket activation passes (`SD_LISTEN_FDS_START`).
pub const LISTEN_FDS_START: i32 = 3;

/// Takes the `count` descriptors that systemd's socket activation passed to this process, from
/// [`LISTEN_FDS_START`] on, each marked close-on-exec. Call it once, before anything else may own
/// those numbers.
///
/// # Errors
///
/// A descriptor of the range that is not open, which means the environment named descriptors this
/// process does not have.
pub fn take_activated_fds(count: usize) -> io::Result<Vec<OwnedFd>> {
    const F_GETFD: c_int = 1;
    const F_SETFD: c_int = 2;
    const FD_CLOEXEC: c_int = 1;
    unsafe extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }
    let mut fds = Vec::with_capacity(count);
    for i in 0..count {
        let fd = LISTEN_FDS_START
            + c_int::try_from(i).map_err(|_| io::Error::other("too many descriptors"))?;
        // SAFETY: plain fcntl on a descriptor number; F_GETFD only reads its flags.
        if unsafe { fcntl(fd, F_GETFD) } == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: as above; F_SETFD sets the close-on-exec flag of the descriptor.
        unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) };
        // SAFETY: the descriptor is open, and socket activation hands it to this process, which
        // takes it here once.
        fds.push(unsafe { OwnedFd::from_raw_fd(fd) });
    }
    Ok(fds)
}
