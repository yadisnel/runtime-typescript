//! The servers that a program starts in its code: the operations that `std/http/serve.ts` asks for. They go on with the
//! numbers of [`crate::ahead_calls`].

#[cfg(target_os = "linux")]
mod open;
#[cfg(any(target_os = "linux", test))]
mod ports;

use std::net::IpAddr;
use std::rc::Rc;

use rt_abi::calls::{Answer, Arguments, Asked, Ended};
use rt_abi::request_entry::kept_of;
use rt_std_net::NetError;

use crate::drain::Drain;
use crate::sender::Proxies;

#[cfg(target_os = "linux")]
pub use open::{Base, serve_in_code, set_base};
#[cfg(target_os = "linux")]
pub(crate) use open::{begin, ended};

/// The number of [`Operation::Listen`].
pub(crate) const FIRST: i64 = 41;
/// The number of [`Operation::ServerOf`], the last one.
pub(crate) const LAST: i64 = FIRST + 2;
/// The number that a request of the server of `src/main.ts` gives.
const OF_MAIN: i64 = 0;
/// The times of the program are in nanoseconds, and those of `rt.toml` in microseconds.
const NANOS_OF_MICRO: u64 = 1_000;
/// The code of options that are wrong.
const WRONG: &str = "ERR_SERVE_OPTIONS";

/// The keys of `rt.toml` that the options `limits` of a server take the place of, in the order of `withLimits` of
/// `std/http/serve.ts`. The times are in microseconds.
const LIMITS: [&str; 6] = [
    "limits.body",
    "limits.headers",
    "limits.header_count",
    "limits.header_timeout",
    "limits.idle_timeout",
    "limits.request_timeout",
];

/// An operation; its number is its place after [`FIRST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    /// Takes what [`Wanted::read`] reads. Gives the number of the server and its port.
    Listen,
    /// Takes the number of a server and the nanoseconds that its connections have to finish, or -1. It waits for them.
    Stop,
    /// Takes the number of a request and gives that of its server, 0 for the one of `src/main.ts`.
    ServerOf,
}

impl Operation {
    fn of(asked: &Asked) -> Option<Self> {
        match asked.operation.checked_sub(FIRST)? {
            0 => Some(Self::Listen),
            1 => Some(Self::Stop),
            2 => Some(Self::ServerOf),
            _ => None,
        }
    }
}

/// How a server speaks HTTP/2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Http2 {
    /// It does not.
    Off,
    /// The clients choose it in TLS.
    WithTls,
    /// Also in plain text, by its first bytes.
    InPlainText,
}

/// What a program wants of a server. What it does not say is as the project says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// Where it listens.
    pub port: Option<u16>,
    /// The number of its `TlsServerConfig`.
    pub tls: Option<i64>,
    /// How it speaks HTTP/2.
    pub http2: Http2,
    /// The limits, in the order of [`LIMITS`].
    limits: [Option<u64>; LIMITS.len()],
    /// The proxies that say who their clients are.
    pub proxies: Option<Proxies>,
    /// The address where it listens.
    pub host: Option<IpAddr>,
}

fn wrong(message: String) -> NetError {
    NetError { code: WRONG, syscall: "listen", message }
}

impl Wanted {
    /// Reads the port, the number of the certificate, how to speak HTTP/2 and the limits, each of them -1 when it is
    /// not given; whether there are proxies; the address, or an empty text, and the blocks of the proxies.
    ///
    /// # Errors
    ///
    /// The address or the block that is none.
    pub fn read(given: &mut Arguments) -> Result<Self, NetError> {
        let (port, tls) = (given.given(), Some(given.number()).filter(|number| *number >= 0));
        let http2 = match given.number() {
            0 => Http2::Off,
            1 => Http2::WithTls,
            _ => Http2::InPlainText,
        };
        let limits = LIMITS.map(|key| {
            let limit: u64 = given.given()?;
            // A part of a microsecond is one more.
            Some(if key.ends_with("timeout") { limit.div_ceil(NANOS_OF_MICRO) } else { limit })
        });
        let (has_proxies, host) = (given.flag(), given.text());
        let host = if host.is_empty() {
            None
        } else {
            Some(host.parse().map_err(|_| wrong(format!("'{host}' is no IP address where a server can listen")))?)
        };
        let blocks = given.texts();
        let read = Proxies::of(&blocks).map_err(|block| wrong(format!("'{block}' is no block of IP addresses")))?;
        Ok(Self { port, tls, http2, limits, proxies: has_proxies.then_some(read), host })
    }

    /// The limit that takes the place of the key `key` of `rt.toml`.
    #[must_use]
    pub fn limit(&self, key: &str) -> Option<u64> {
        LIMITS.iter().position(|own| *own == key).and_then(|place| self.limits[place])
    }
}

/// The server of a request that came to one of these, which the request keeps.
#[derive(Debug)]
pub struct Own {
    /// Its number in the core.
    pub number: i64,
    /// The most bytes of a body, for the ones that the program decodes.
    pub body: u64,
    /// Its connections.
    pub drain: Rc<Drain>,
}

/// Whether `asked` is for an operation of this module.
#[must_use]
pub fn has(asked: &Asked) -> bool {
    Operation::of(asked).is_some()
}

/// The answer of a call that failed: its message, its code and the system call.
fn failed(error: NetError) -> Answer {
    Answer::of_texts(vec![error.message, error.code.to_owned(), error.syscall.to_owned()])
}

#[cfg(not(target_os = "linux"))]
mod open {
    //! Only Linux has the engine of the servers.

    use std::future::Future;

    use rt_std_net::NetError;

    use super::Wanted;

    pub(super) fn listen(_: &Wanted) -> Result<(i64, u16), NetError> {
        let message = "listen EOPNOTSUPP: a server needs Linux".to_owned();
        Err(NetError { code: "EOPNOTSUPP", syscall: "listen", message })
    }

    pub(super) fn stop(_: i64, _: Option<u64>) -> impl Future<Output = ()> {
        std::future::ready(())
    }
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// Why a server does not start, and an empty answer for an operation that waits.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    match operation {
        Some(Operation::Listen) => {
            let opened = Wanted::read(&mut given).and_then(|wanted| open::listen(&wanted));
            let (number, port) = opened.map_err(failed)?;
            Ok(Answer::of_numbers(vec![number, port.into()]))
        }
        Some(Operation::ServerOf) => {
            let own = kept_of::<Own>(given.number());
            Ok(Answer::of_numbers(vec![own.map_or(OF_MAIN, |own| own.number)]))
        }
        Some(Operation::Stop) | None => Err(Answer::default()),
    }
}

/// Runs an operation that waits.
///
/// # Errors
///
/// An empty answer for one that does not wait.
pub async fn wait(asked: Asked) -> Ended {
    if Operation::of(&asked) != Some(Operation::Stop) {
        return Err(Answer::default());
    }
    let mut given = asked.arguments();
    open::stop(given.number(), given.given()).await;
    Ok(Answer::default())
}
