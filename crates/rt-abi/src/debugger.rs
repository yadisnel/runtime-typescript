//! Whether a debugger traces the process, which a `debugger` statement asks before it stops.

/// Where Linux says who traces the process.
#[cfg(target_os = "linux")]
const STATUS: &str = "/proc/self/status";
/// The line of the process that traces this one, which is 0 without any.
const TRACER: &str = "TracerPid:";

/// Whether a debugger traces the process now. A file that cannot be read says that none does.
#[cfg(target_os = "linux")]
pub(crate) fn is_attached() -> bool {
    std::fs::read(STATUS).is_ok_and(|status| has_tracer(&String::from_utf8_lossy(&status)))
}

/// The programs run on this system only in the tests of the compiler, which nothing traces.
#[cfg(not(target_os = "linux"))]
pub(crate) const fn is_attached() -> bool {
    false
}

/// Whether `status`, the text of `/proc/<pid>/status`, names a process that traces it.
#[must_use]
pub fn has_tracer(status: &str) -> bool {
    let tracer = status.lines().find_map(|line| line.strip_prefix(TRACER));
    tracer.and_then(|pid| pid.trim().parse::<u32>().ok()).is_some_and(|pid| pid != 0)
}
