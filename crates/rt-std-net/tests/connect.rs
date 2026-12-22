//! The attempts to connect, with a clock that the test moves.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::io;
use std::net::IpAddr;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_std_net::connect::{connect, in_turn};

/// A clock whose time goes to the next end when everything waits.
#[derive(Default)]
struct Clock {
    now: Cell<u64>,
    ends: RefCell<BTreeSet<u64>>,
}

impl Clock {
    async fn wait(&self, milliseconds: u64) {
        let end = self.now.get() + milliseconds;
        self.ends.borrow_mut().insert(end);
        poll_fn(|_| if self.now.get() >= end { Poll::Ready(()) } else { Poll::Pending }).await;
    }

    fn run<T>(&self, future: impl Future<Output = T>) -> T {
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                return value;
            }
            self.now.set(self.ends.borrow_mut().pop_first().expect("something to wait for"));
        }
    }
}

/// An address, how long it takes, and the error it gives.
type Host = (&'static str, u64, Option<io::ErrorKind>);

fn ip(text: &str) -> IpAddr {
    text.parse().expect(text)
}

/// The address that connects, or the error; the time; and the attempts with their start.
fn attempt(hosts: &[Host]) -> (Result<String, io::ErrorKind>, u64, Vec<(String, u64)>) {
    let (clock, started) = (Clock::default(), RefCell::new(Vec::new()));
    let start = async |address: IpAddr| {
        started.borrow_mut().push((address.to_string(), clock.now.get()));
        let (_, time, error) = hosts.iter().find(|host| ip(host.0) == address).expect("a host");
        clock.wait(*time).await;
        error.map_or(Ok(address.to_string()), |kind| Err(kind.into()))
    };
    let sleep = |time: Duration| clock.wait(u64::try_from(time.as_millis()).expect("a short time"));
    let addresses: Vec<IpAddr> = hosts.iter().map(|host| ip(host.0)).collect();
    let result = clock.run(connect(&addresses, &start, sleep)).map_err(|e| e.kind());
    (result, clock.now.get(), started.take())
}

const REFUSED: Option<io::ErrorKind> = Some(io::ErrorKind::ConnectionRefused);
const UNREACHABLE: Option<io::ErrorKind> = Some(io::ErrorKind::NetworkUnreachable);

fn starts(list: &[(&str, u64)]) -> Vec<(String, u64)> {
    list.iter().map(|(address, at)| ((*address).to_owned(), *at)).collect()
}

#[test]
fn the_families_take_turns() {
    let order = |list: &[&str]| {
        in_turn(&list.iter().map(|text| ip(text)).collect::<Vec<_>>()).iter().map(IpAddr::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        order(&["10.0.0.1", "10.0.0.2", "10.0.0.3", "::1", "::2"]),
        ["::1", "10.0.0.1", "::2", "10.0.0.2", "10.0.0.3"]
    );
    assert_eq!(order(&["::1", "::2", "10.0.0.1"]), ["::1", "10.0.0.1", "::2"]);
    assert!(order(&[]).is_empty());
}

#[test]
fn a_fast_address_is_the_only_attempt() {
    let found = attempt(&[("10.0.0.1", 10, None), ("::1", 200, None)]);
    assert_eq!(found, (Ok("::1".into()), 200, starts(&[("::1", 0)])));
}

#[test]
fn a_slow_address_does_not_stop_the_next() {
    let found = attempt(&[("10.0.0.1", 10, None), ("::1", 60_000, None)]);
    assert_eq!(found, (Ok("10.0.0.1".into()), 260, starts(&[("::1", 0), ("10.0.0.1", 250)])));
    // The first one still wins when it answers before the second.
    let found = attempt(&[("10.0.0.1", 100, None), ("::1", 300, None)]);
    assert_eq!((found.0, found.1), (Ok("::1".into()), 300));
}

#[test]
fn a_failure_gives_the_turn_at_once() {
    let found = attempt(&[("10.0.0.1", 10, None), ("::1", 5, UNREACHABLE)]);
    assert_eq!(found, (Ok("10.0.0.1".into()), 15, starts(&[("::1", 0), ("10.0.0.1", 5)])));
}

#[test]
fn the_first_error_is_the_one_that_is_told() {
    let hosts = [("10.0.0.1", 5, REFUSED), ("10.0.0.2", 1000, REFUSED), ("::1", 5, UNREACHABLE)];
    let found = attempt(&hosts);
    let expected = starts(&[("::1", 0), ("10.0.0.1", 5), ("10.0.0.2", 10)]);
    assert_eq!(found, (Err(io::ErrorKind::NetworkUnreachable), 1010, expected));
    assert_eq!(attempt(&[]).0, Err(io::ErrorKind::AddrNotAvailable));
}
