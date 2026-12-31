//! The errors that the program sees as a `NetError`.

use std::fmt;
use std::io;

use crate::dns;

/// Why an operation of the network failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetError {
    /// The stable code of the error in the program: the name that POSIX gives to an error of the system.
    pub code: &'static str,
    /// The operation, as `connect` or `read`; that of the resolver is `getaddrinfo`.
    pub syscall: &'static str,
    /// What the program reads.
    pub message: String,
}

impl NetError {
    /// The error `e` of the system in `syscall`, on an address, a path or nothing.
    #[must_use]
    pub fn system(e: &io::Error, syscall: &'static str, place: &str) -> Self {
        if let Some(e) = e.get_ref().and_then(|e| e.downcast_ref::<rt_tls::Error>()) {
            return Self::of_tls(*e, syscall);
        }
        let code = match (e.raw_os_error(), e.kind()) {
            (Some(errno), _) => rt_std_fs::posix_name(errno),
            (None, io::ErrorKind::ConnectionReset) => "ECONNRESET",
            (None, io::ErrorKind::TimedOut) => "ETIMEDOUT",
            (None, io::ErrorKind::AddrNotAvailable) => "EADDRNOTAVAIL",
            (None, io::ErrorKind::Unsupported) => "EOPNOTSUPP",
            (None, io::ErrorKind::InvalidInput) => "EINVAL",
            (None, io::ErrorKind::InvalidFilename) => "ENAMETOOLONG",
            // It was closed while the operation waited.
            (None, io::ErrorKind::NotConnected) => "EBADF",
            (None, _) => "EIO",
        };
        let space = if place.is_empty() { "" } else { " " };
        Self { code, syscall, message: format!("{syscall} {code}{space}{place}") }
    }

    pub(crate) fn of(syscall: &'static str, place: &str) -> impl FnOnce(io::Error) -> Self {
        move |e| Self::system(&e, syscall, place)
    }

    fn of_tls(e: rt_tls::Error, syscall: &'static str) -> Self {
        use rt_tls::{Alert, Error};
        let code = match e {
            Error::Certificate(_) | Error::StapleRequired | Error::Local(Alert::BadCertificateStatusResponse) => {
                "ERR_TLS_CERT"
            }
            Error::KeyLimit => "ERR_TLS_KEY_LIMIT",
            Error::Local(_) | Error::Peer(_) | Error::Closed => "ERR_TLS_HANDSHAKE",
        };
        Self { code, syscall, message: format!("{syscall} {code}: {e}") }
    }

    /// An operation that took longer than the program waits.
    pub(crate) fn late(syscall: &'static str, place: &str) -> Self {
        Self::system(&io::ErrorKind::TimedOut.into(), syscall, place)
    }

    /// A connection that the policy of a client refuses.
    pub(crate) fn blocked(place: &str, why: &str) -> Self {
        let code = "ERR_DESTINATION_BLOCKED";
        Self { code, syscall: "connect", message: format!("connect {code} {place}: {why}") }
    }

    /// An operation on something that is closed.
    pub(crate) fn closed(syscall: &'static str) -> Self {
        Self { code: "EBADF", syscall, message: format!("{syscall} EBADF: the socket is closed") }
    }
}

impl From<dns::Error> for NetError {
    fn from(e: dns::Error) -> Self {
        Self { code: e.code(), syscall: "getaddrinfo", message: e.to_string() }
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for NetError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_the_operation_the_name_and_the_place() {
        let refused = NetError::system(&io::ErrorKind::TimedOut.into(), "connect", "127.0.0.1:80");
        assert_eq!((refused.code, refused.to_string().as_str()), ("ETIMEDOUT", "connect ETIMEDOUT 127.0.0.1:80"));
        assert_eq!(NetError::system(&io::Error::from_raw_os_error(32), "write", "").to_string(), "write EPIPE");
        let missing = NetError::from(dns::Error::NotFound("a.test".to_owned()));
        assert_eq!((missing.code, missing.syscall), ("ERR_DNS_NOTFOUND", "getaddrinfo"));
    }
}
