//! Where the server listens.

use std::cell::RefCell;
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// The variable of the environment that changes the port.
pub const PORT_VARIABLE: &str = "PORT";

/// `server.hostname` and `server.port` of a program without them in its `rt.toml`.
pub const DEFAULT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 3000);

/// `EADDRINUSE` of `<errno.h>`.
#[cfg(target_os = "linux")]
const EADDRINUSE: i32 = 98;
#[cfg(not(target_os = "linux"))]
const EADDRINUSE: i32 = 48;

/// `PORT` is not a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrongPort(String);

impl fmt::Display for WrongPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the variable {PORT_VARIABLE} is '{}', which is not a port from 0 to 65535", self.0)
    }
}

impl std::error::Error for WrongPort {}

thread_local! {
    /// The addresses where this core listens.
    static TAKEN: RefCell<Vec<SocketAddr>> = const { RefCell::new(Vec::new()) };
}

/// The address of a server of this core, which no other one can have until this is dropped. The kernel shares the
/// connections between two sockets of one process at the same address, so nobody else would tell.
#[derive(Debug)]
pub struct Taken(SocketAddr);

impl Taken {
    /// Takes `address`. With the port 0 each server gets another one.
    ///
    /// # Errors
    ///
    /// `EADDRINUSE` when a server of this core has it.
    pub fn of(address: SocketAddr) -> io::Result<Self> {
        TAKEN.with_borrow_mut(|taken| {
            if address.port() != 0 && taken.iter().any(|own| overlap(*own, address)) {
                return Err(io::Error::from_raw_os_error(EADDRINUSE));
            }
            taken.push(address);
            Ok(Self(address))
        })
    }

    /// Says that the server listens at `address`: the system has chosen its port.
    pub fn is_at(&mut self, address: SocketAddr) {
        TAKEN.with_borrow_mut(|taken| {
            if let Some(own) = taken.iter_mut().find(|own| **own == self.0) {
                *own = address;
            }
        });
        self.0 = address;
    }
}

/// Whether a connection may be for both addresses: one that is not of a single interface takes those of all.
fn overlap(one: SocketAddr, other: SocketAddr) -> bool {
    let takes = |all: IpAddr, ip: IpAddr| all == ip || all.is_unspecified() && (all.is_ipv6() || ip.is_ipv4());
    one.port() == other.port() && (takes(one.ip(), other.ip()) || takes(other.ip(), one.ip()))
}

impl Drop for Taken {
    fn drop(&mut self) {
        TAKEN.with_borrow_mut(|taken| {
            if let Some(place) = taken.iter().position(|own| *own == self.0) {
                taken.swap_remove(place);
            }
        });
    }
}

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
