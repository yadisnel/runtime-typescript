//! The change of the times of a file by its path: opening it would ask for its permissions, and wait for the other end of a
//! pipe.

use std::io;
use std::path::Path;

use crate::ops::{EINVAL, Nanoseconds, SECOND};

/// The seconds since the epoch and the nanoseconds after them, or `EINVAL` past what the system counts.
fn parts(time: Nanoseconds) -> io::Result<(i64, i64)> {
    let part = |value: Nanoseconds| i64::try_from(value).map_err(|_| io::Error::from_raw_os_error(EINVAL));
    Ok((part(time.div_euclid(SECOND))?, part(time.rem_euclid(SECOND))?))
}

#[cfg(target_os = "linux")]
pub(crate) fn set(path: &Path, accessed: Nanoseconds, modified: Nanoseconds) -> io::Result<()> {
    rt_engine::engine::core::posix::set_file_times(path, parts(accessed)?, parts(modified)?)
}

/// The tests run on macOS too, where the library has no call that takes a path.
#[cfg(not(target_os = "linux"))]
pub(crate) fn set(path: &Path, accessed: Nanoseconds, modified: Nanoseconds) -> io::Result<()> {
    use std::fs::{FileTimes, OpenOptions};
    use std::os::unix::fs::OpenOptionsExt;
    use std::time::{Duration, SystemTime};
    /// `O_NONBLOCK` of macOS.
    const AT_ONCE: i32 = 4;
    let time = |(seconds, rest): (i64, i64)| {
        let whole = Duration::from_secs(seconds.unsigned_abs());
        let epoch = SystemTime::UNIX_EPOCH;
        let start = if seconds < 0 { epoch.checked_sub(whole) } else { epoch.checked_add(whole) };
        let time = start.and_then(|start| start.checked_add(Duration::from_nanos(rest.unsigned_abs())));
        time.ok_or_else(|| io::Error::from_raw_os_error(EINVAL))
    };
    let times = FileTimes::new().set_accessed(time(parts(accessed)?)?).set_modified(time(parts(modified)?)?);
    OpenOptions::new().read(true).custom_flags(AT_ONCE).open(path)?.set_times(times)
}
