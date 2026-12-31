//! Who traces the process, from what Linux says of it.

/// Where Linux says it.
#[cfg(target_os = "linux")]
const STATUS: &str = "/proc/self/status";
/// The line of the process that traces this one, which is 0 without any.
const TRACER: &str = "TracerPid:";

/// The signal that stops the process in its debugger.
#[cfg(target_os = "linux")]
const SIGTRAP: i32 = 5;

/// Whether a debugger traces the process now, and the thread can stop in it: the threads of the runtime block the
/// signals that they do not handle, and one that the thread sends itself would wait. A file that cannot be read says
/// that none does.
#[cfg(target_os = "linux")]
pub(crate) fn is_attached() -> bool {
    std::fs::read(STATUS).is_ok_and(|status| has_tracer(&String::from_utf8_lossy(&status)))
        && rt_engine::engine::core::posix::unblock_signal(SIGTRAP).is_ok()
}

/// Whether `status`, the text of `/proc/<pid>/status`, names a process that traces it.
#[must_use]
pub fn has_tracer(status: &str) -> bool {
    let tracer = status.lines().find_map(|line| line.strip_prefix(TRACER));
    tracer.and_then(|pid| pid.trim().parse::<u32>().ok()).is_some_and(|pid| pid != 0)
}
