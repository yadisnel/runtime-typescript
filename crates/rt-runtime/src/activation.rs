//! Socket activation by systemd (002 FR-014): when `LISTEN_PID` is this process and `LISTEN_FDS` is set, the
//! descriptors from 3 on are listening sockets the service manager opened for it, named by `LISTEN_FDNAMES` (separated
//! by `:`). [`names`] reads the variables without I/O; `Builder::build` then takes the descriptors and keeps them, by
//! name, for [`listen`](crate::listen), which takes them as a handover's.

use std::fmt;

/// The name systemd gives a descriptor without `LISTEN_FDNAMES`.
const UNNAMED: &str = "unknown";

/// Socket activation variables that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationError {
    /// `LISTEN_FDS` is not a number.
    Count(String),
    /// `LISTEN_FDNAMES` names another number of descriptors than `LISTEN_FDS` counts.
    Names {
        /// The count of `LISTEN_FDS`.
        count: usize,
        /// The names of `LISTEN_FDNAMES`.
        names: usize,
    },
}

impl fmt::Display for ActivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(value) => write!(f, "LISTEN_FDS is `{value}`: give a number of descriptors"),
            Self::Names { count, names } => {
                write!(f, "LISTEN_FDNAMES names {names} descriptors and LISTEN_FDS counts {count}")
            }
        }
    }
}

impl std::error::Error for ActivationError {}

/// The names of the descriptors activated for process `pid`, in order from descriptor 3, given `LISTEN_PID`,
/// `LISTEN_FDS` and `LISTEN_FDNAMES`; empty when they are not set or name another process.
///
/// # Errors
///
/// A `LISTEN_FDS` that is not a number, or a `LISTEN_FDNAMES` with another number of names.
pub fn names(
    pid: u32,
    listen_pid: Option<&str>,
    listen_fds: Option<&str>,
    listen_fdnames: Option<&str>,
) -> Result<Vec<String>, ActivationError> {
    let ours = listen_pid.and_then(|p| p.trim().parse::<u32>().ok()) == Some(pid);
    let Some(count) = listen_fds.filter(|_| ours) else {
        return Ok(Vec::new());
    };
    let count: usize = count.trim().parse().map_err(|_| ActivationError::Count(count.to_owned()))?;
    match listen_fdnames {
        None => Ok(vec![UNNAMED.to_owned(); count]),
        Some(names) => {
            let names: Vec<String> = names.split(':').map(str::to_owned).collect();
            if names.len() == count || count == 0 {
                Ok(if count == 0 { Vec::new() } else { names })
            } else {
                Err(ActivationError::Names { count, names: names.len() })
            }
        }
    }
}
