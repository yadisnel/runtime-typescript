//! The names of the errors of the system.

/// The names that POSIX gives to the errors 1 to 34, the same numbers on every system but 11.
const COMMON: [&str; 34] = [
    "EPERM", "ENOENT", "ESRCH", "EINTR", "EIO", "ENXIO", "E2BIG", "ENOEXEC", "EBADF", "ECHILD", "EAGAIN", "ENOMEM",
    "EACCES", "EFAULT", "ENOTBLK", "EBUSY", "EEXIST", "EXDEV", "ENODEV", "ENOTDIR", "EISDIR", "EINVAL", "ENFILE",
    "EMFILE", "ENOTTY", "ETXTBSY", "EFBIG", "ENOSPC", "ESPIPE", "EROFS", "EMLINK", "EPIPE", "EDOM", "ERANGE",
];

/// The other errors that an operation on files or on the network gives.
#[cfg(target_os = "linux")]
const OTHERS: [(i32, &str); 28] = [
    (35, "EDEADLK"),
    (36, "ENAMETOOLONG"),
    (38, "ENOSYS"),
    (39, "ENOTEMPTY"),
    (40, "ELOOP"),
    (71, "EPROTO"),
    (75, "EOVERFLOW"),
    (88, "ENOTSOCK"),
    (89, "EDESTADDRREQ"),
    (90, "EMSGSIZE"),
    (92, "ENOPROTOOPT"),
    (95, "EOPNOTSUPP"),
    (97, "EAFNOSUPPORT"),
    (98, "EADDRINUSE"),
    (99, "EADDRNOTAVAIL"),
    (100, "ENETDOWN"),
    (101, "ENETUNREACH"),
    (103, "ECONNABORTED"),
    (104, "ECONNRESET"),
    (105, "ENOBUFS"),
    (106, "EISCONN"),
    (107, "ENOTCONN"),
    (110, "ETIMEDOUT"),
    (111, "ECONNREFUSED"),
    (112, "EHOSTDOWN"),
    (113, "EHOSTUNREACH"),
    (116, "ESTALE"),
    (122, "EDQUOT"),
];
/// The numbers of macOS, where the tests also run.
#[cfg(not(target_os = "linux"))]
const OTHERS: [(i32, &str); 20] = [
    (39, "EDESTADDRREQ"),
    (40, "EMSGSIZE"),
    (47, "EAFNOSUPPORT"),
    (48, "EADDRINUSE"),
    (49, "EADDRNOTAVAIL"),
    (50, "ENETDOWN"),
    (51, "ENETUNREACH"),
    (53, "ECONNABORTED"),
    (54, "ECONNRESET"),
    (55, "ENOBUFS"),
    (56, "EISCONN"),
    (57, "ENOTCONN"),
    (60, "ETIMEDOUT"),
    (61, "ECONNREFUSED"),
    (62, "ELOOP"),
    (63, "ENAMETOOLONG"),
    (64, "EHOSTDOWN"),
    (65, "EHOSTUNREACH"),
    (66, "ENOTEMPTY"),
    (69, "EDQUOT"),
];

/// The POSIX name of an error of the system, or `EIO` for one that has none here.
#[must_use]
pub fn posix_name(errno: i32) -> &'static str {
    let common = usize::try_from(errno).ok().and_then(|at| COMMON.get(at.checked_sub(1)?).copied());
    let other = OTHERS.iter().find(|(number, _)| *number == errno).map(|(_, name)| *name);
    common.or(other).unwrap_or("EIO")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_the_names_of_posix() {
        for (errno, expected) in [(1, "EPERM"), (2, "ENOENT"), (13, "EACCES"), (28, "ENOSPC"), (34, "ERANGE")] {
            assert_eq!(posix_name(errno), expected);
        }
        for (errno, expected) in OTHERS {
            assert_eq!(posix_name(errno), expected);
        }
        for errno in [i32::MIN, -1, 0, 9999] {
            assert_eq!(posix_name(errno), "EIO");
        }
    }

    #[test]
    fn messages_say_what_failed_and_where() {
        let error = Error::of("open", Path::new("/a/b"))(io::Error::from_raw_os_error(2));
        assert_eq!((error.code(), error.to_string().as_str()), ("ENOENT", "ENOENT: open /a/b"));
        let error = Error::of("read", Path::new("a"))(io::Error::other("no number"));
        assert_eq!(error.code(), "EIO");
        assert_eq!(Error::InvalidPath.code(), "ERR_INVALID_PATH");
        assert_eq!(Error::InvalidPath.to_string(), "a path is empty or has a NUL byte");
        let error = Error::UnsafeRemove("/".to_owned());
        assert_eq!(error.code(), "ERR_FS_UNSAFE_REMOVE");
        assert_eq!(error.to_string(), "the root and the working folder are not removed: /");
    }
}
