//! Connecting to a host with several addresses, "Happy Eyeballs" (RFC 8305, section 5).

use std::future::{Future, poll_fn};
use std::io;
use std::net::IpAddr;
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

/// How long an attempt has before the next one starts beside it.
pub const NEXT_ATTEMPT: Duration = Duration::from_millis(250);

/// The order of the attempts: IPv6 first and then one of each family in turn.
#[must_use]
pub fn in_turn(addresses: &[IpAddr]) -> Vec<IpAddr> {
    let (mut v6, mut v4): (Vec<_>, Vec<_>) = addresses.iter().partition(|address| address.is_ipv6());
    let turns = v6.len().max(v4.len());
    let (mut v6, mut v4) = (v6.drain(..), v4.drain(..));
    (0..turns).flat_map(|_| [v6.next(), v4.next()]).flatten().collect()
}

/// Connects with `connect` to the first of `addresses` that answers. The next attempt starts when one fails, or after
/// `sleep` of [`NEXT_ATTEMPT`] with the others still going. The attempts that lose are dropped.
///
/// # Errors
///
/// That of the first attempt when all fail, or [`io::ErrorKind::AddrNotAvailable`] without addresses.
pub async fn connect<T, C, S>(
    addresses: &[IpAddr],
    connect: impl Fn(IpAddr) -> C,
    sleep: impl Fn(Duration) -> S,
) -> io::Result<T>
where
    C: Future<Output = io::Result<T>>,
    S: Future<Output = ()>,
{
    let mut waiting = in_turn(addresses).into_iter();
    let mut going: Vec<Pin<Box<C>>> = Vec::new();
    let mut failure = None;
    loop {
        going.extend(waiting.next().map(|address| Box::pin(connect(address))));
        if going.is_empty() {
            return Err(failure.unwrap_or_else(|| io::ErrorKind::AddrNotAvailable.into()));
        }
        // The last attempts have nobody to give the turn to.
        let mut turn = (waiting.len() > 0).then(|| Box::pin(sleep(NEXT_ATTEMPT)));
        let result = poll_fn(|context| {
            for (at, attempt) in going.iter_mut().enumerate() {
                if let Poll::Ready(result) = attempt.as_mut().poll(context) {
                    return Poll::Ready(Some((at, result)));
                }
            }
            match turn.as_mut().map(|turn| turn.as_mut().poll(context)) {
                Some(Poll::Ready(())) => Poll::Ready(None),
                _ => Poll::Pending,
            }
        });
        match result.await {
            Some((_, Ok(connected))) => return Ok(connected),
            Some((at, Err(e))) => {
                drop(going.remove(at));
                failure.get_or_insert(e);
            }
            None => {}
        }
    }
}
