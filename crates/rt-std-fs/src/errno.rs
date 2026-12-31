//! The names of the errors of the system.

/// The names that POSIX gives to the errors 1 to 34, the same numbers on every system but 11.
const COMMON: [&str; 34] = [
    "EPERM", "ENOENT", "ESRCH", "EINTR", "EIO", "ENXIO", "E2BIG", "ENOEXEC", "EBADF", "ECHILD", "EAGAIN", "ENOMEM",
    "EACCES", "EFAULT", "ENOTBLK", "EBUSY", "EEXIST", "EXDEV", "ENODEV", "ENOTDIR", "EISDIR", "EINVAL", "ENFILE",
    "EMFILE", "ENOTTY", "ETXTBSY", "EFBIG", "ENOSPC", "ESPIPE", "EROFS", "EMLINK", "EPIPE", "EDOM", "ERANGE",
];

/// The other errors of POSIX, by the numbers of Linux.
#[cfg(target_os = "linux")]
const OTHERS: [(i32, &str); 47] = [
    (35, "EDEADLK"),
    (36, "ENAMETOOLONG"),
    (37, "ENOLCK"),
    (38, "ENOSYS"),
    (39, "ENOTEMPTY"),
    (40, "ELOOP"),
    (42, "ENOMSG"),
    (43, "EIDRM"),
    (60, "ENOSTR"),
    (61, "ENODATA"),
    (62, "ETIME"),
    (63, "ENOSR"),
    (67, "ENOLINK"),
    (71, "EPROTO"),
    (72, "EMULTIHOP"),
    (74, "EBADMSG"),
    (75, "EOVERFLOW"),
    (84, "EILSEQ"),
    (88, "ENOTSOCK"),
    (89, "EDESTADDRREQ"),
    (90, "EMSGSIZE"),
    (91, "EPROTOTYPE"),
    (92, "ENOPROTOOPT"),
    (93, "EPROTONOSUPPORT"),
    (95, "EOPNOTSUPP"),
    (97, "EAFNOSUPPORT"),
    (98, "EADDRINUSE"),
    (99, "EADDRNOTAVAIL"),
    (100, "ENETDOWN"),
    (101, "ENETUNREACH"),
    (102, "ENETRESET"),
    (103, "ECONNABORTED"),
    (104, "ECONNRESET"),
    (105, "ENOBUFS"),
    (106, "EISCONN"),
    (107, "ENOTCONN"),
    (110, "ETIMEDOUT"),
    (111, "ECONNREFUSED"),
    (112, "EHOSTDOWN"),
    (113, "EHOSTUNREACH"),
    (114, "EALREADY"),
    (115, "EINPROGRESS"),
    (116, "ESTALE"),
    (122, "EDQUOT"),
    (125, "ECANCELED"),
    (130, "EOWNERDEAD"),
    (131, "ENOTRECOVERABLE"),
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
}
