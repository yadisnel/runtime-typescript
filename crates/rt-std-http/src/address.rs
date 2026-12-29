//! Where the server listens (014 FR-002).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// The variable of the environment that changes the port.
pub const PORT_VARIABLE: &str = "PORT";

/// `server.hostname` and `server.port` of a program without them in its `rt.toml`.
pub const DEFAULT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 3000);

/// `PORT` is not a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrongPort(String);

impl fmt::Display for WrongPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the variable {PORT_VARIABLE} is '{}', which is not a port from 0 to 65535", self.0)
    }
}

impl std::error::Error for WrongPort {}

/// `configured` with the port that `variable`, the value of `PORT`, says. An empty value is as none.
///
/// # Errors
///
/// [`WrongPort`] for a value that is not a port.
pub fn choose(configured: SocketAddr, variable: Option<&str>) -> Result<SocketAddr, WrongPort> {
    let Some(text) = variable.filter(|text| !text.is_empty()) else { return Ok(configured) };
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    let port = text.parse().ok().filter(|_| is_number).ok_or_else(|| WrongPort(text.to_owned()))?;
    Ok(SocketAddr::new(configured.ip(), port))
}
