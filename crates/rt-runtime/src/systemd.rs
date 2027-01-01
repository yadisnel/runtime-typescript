//! What the process tells whoever started it, as `sd_notify(3)` says: systemd, or `rt dev`.

use std::io;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::time::Duration;

/// The variable with the address of the socket.
const SOCKET_VARIABLE: &str = "NOTIFY_SOCKET";
/// The variable with the microseconds that systemd waits for a sign of life.
const PERIOD_VARIABLE: &str = "WATCHDOG_USEC";
/// The variable with the number of the process that has to give it.
const PID_VARIABLE: &str = "WATCHDOG_PID";

/// The process answers requests.
pub const READY: &str = "READY=1";
/// The process ends.
pub const STOPPING: &str = "STOPPING=1";
/// The process is alive.
pub const ALIVE: &str = "WATCHDOG=1";

/// The process with the number `pid` is the main one of the service, in the place of another.
#[must_use]
pub fn main_is(pid: u32) -> String {
    format!("MAINPID={pid}")
}

/// Sends `state` to the socket at `address`: a path, or a name that starts with `@`, which only Linux has.
///
/// # Errors
///
/// An address that is not one, and the system error of sending.
pub fn send(address: &str, state: &str) -> io::Result<()> {
    let address = match address.strip_prefix('@') {
        Some(name) => abstract_address(name)?,
        None => SocketAddr::from_pathname(address)?,
    };
    UnixDatagram::unbound()?.send_to_addr(state.as_bytes(), &address).map(|_| ())
}

#[cfg(target_os = "linux")]
fn abstract_address(name: &str) -> io::Result<SocketAddr> {
    use std::os::linux::net::SocketAddrExt as _;
    SocketAddr::from_abstract_name(name)
}

#[cfg(not(target_os = "linux"))]
fn abstract_address(name: &str) -> io::Result<SocketAddr> {
    Err(io::Error::new(io::ErrorKind::Unsupported, format!("`@{name}` is a name of Linux")))
}

/// Tells `state` to whoever started the process, if it asked for it. One that has gone changes nothing for the program,
/// so the log says it, unless the process ends too, as with `rt dev` when somebody interrupts both.
pub fn notify(state: &str) {
    let address = std::env::var(SOCKET_VARIABLE).unwrap_or_default();
    if !address.is_empty()
        && let Err(error) = send(&address, state)
        && !(state == STOPPING && has_gone(&error))
    {
        eprintln!("warning: `{state}` was not told to {SOCKET_VARIABLE}: {error}");
    }
}

/// Whether nobody listens at the socket any more.
fn has_gone(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused)
}

/// How often the process says that it is alive: half of the time that systemd waits, as `sd_watchdog_enabled(3)`
/// advises. Nothing when nobody waits, or waits for another process than `pid`. One that took the place of another gives no
/// `pid`: its environment names that one, or the command that started both.
#[must_use]
pub fn period(variable: impl Fn(&str) -> Option<String>, pid: Option<u32>) -> Option<Duration> {
    let is_other = pid.is_some_and(|pid| variable(PID_VARIABLE).is_some_and(|given| given.parse() != Ok(pid)));
    let limit: u64 = variable(PERIOD_VARIABLE)?.parse().ok()?;
    (!is_other && limit > 0).then(|| Duration::from_micros(limit.div_ceil(2)))
}
