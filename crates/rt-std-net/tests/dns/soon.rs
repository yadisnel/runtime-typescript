//! The addresses for a connection, when the servers are slow with one of the families.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn, ready};
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::dns::{RESOLUTION_DELAY, Resolver, Transport};

use crate::server::{address, reply};

const HOST: &str = "a.example";
const A: u8 = 1;
const AAAA: u8 = 28;

/// A server that answers for one family when the test lets it, and a clock that rings when the test says.
#[derive(Default)]
struct Slow {
    late: u8,
    answers: Cell<bool>,
    rings: Cell<bool>,
    waits: RefCell<Vec<Duration>>,
}

async fn until(is_so: &Cell<bool>) {
    poll_fn(|_| if is_so.get() { Poll::Ready(()) } else { Poll::Pending }).await;
}

impl Transport for &Slow {
    async fn udp(&self, _: SocketAddr, query: &[u8], _: Duration) -> io::Result<Vec<u8>> {
        // The type is before the class, at the end.
        let kind = query[query.len() - 3];
        if kind == self.late {
            until(&self.answers).await;
        }
        let found = address(HOST, 60, if kind == A { "192.0.2.1" } else { "2001:db8::1" });
        Ok(reply(query, 0, &[found]))
    }

    fn tcp(&self, _: SocketAddr, _: &[u8], _: Duration) -> impl Future<Output = io::Result<Vec<u8>>> {
        ready(Err(io::ErrorKind::ConnectionRefused.into()))
    }

    async fn pause(&self, time: Duration) {
        self.waits.borrow_mut().push(time);
        until(&self.rings).await;
    }
}

fn resolver(slow: &Slow) -> Resolver<&Slow> {
    let servers = vec![SocketAddr::from(([192, 0, 2, 53], 53))];
    Resolver::new(slow, Config { servers, ..Config::default() }, Hosts::default())
}

fn poll<T>(future: std::pin::Pin<&mut impl Future<Output = T>>) -> Poll<T> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

#[test]
fn a_connection_waits_a_moment_for_the_addresses_of_ipv6() {
    let slow = Slow { late: AAAA, ..Slow::default() };
    let resolver = resolver(&slow);
    let mut soon = pin!(resolver.lookup_soon(HOST));
    assert!(poll(soon.as_mut()).is_pending());
    assert_eq!(*slow.waits.borrow(), [RESOLUTION_DELAY]);
    slow.rings.set(true);
    let v4 = vec!["192.0.2.1".parse().expect("an address")];
    assert_eq!(poll(soon.as_mut()), Poll::Ready(Ok((v4.clone(), false))), "and there may be more");

    let mut all = pin!(resolver.lookup(HOST, None));
    assert!(poll(all.as_mut()).is_pending(), "who asks for the addresses gets both families");
    slow.answers.set(true);
    let both = [v4, vec!["2001:db8::1".parse().expect("an address")]].concat();
    assert_eq!(poll(all.as_mut()), Poll::Ready(Ok(both.clone())));
    assert_eq!(poll(pin!(resolver.lookup_soon(HOST))), Poll::Ready(Ok((both, true))));
}

#[test]
fn a_connection_waits_for_the_addresses_of_ipv4() {
    let slow = Slow { late: A, ..Slow::default() };
    slow.rings.set(true);
    let resolver = resolver(&slow);
    let mut soon = pin!(resolver.lookup_soon(HOST));
    assert!(poll(soon.as_mut()).is_pending());
    assert!(slow.waits.borrow().is_empty());
    slow.answers.set(true);
    assert!(matches!(poll(soon.as_mut()), Poll::Ready(Ok((found, true))) if found.len() == 2));
}
