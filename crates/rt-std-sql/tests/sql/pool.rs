//! The pool of a core (FR-004).

use std::time::Duration;

use rt_std_sql::pool::{Acquired, Options, Pool, Released, Stats, Ticket};

const fn at(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn pool(min: usize, max: usize) -> Pool<u32> {
    Pool::new(Options { min, max, idle_timeout: at(10) })
}

fn wait(pool: &mut Pool<u32>) -> Ticket {
    let Acquired::Wait(ticket) = pool.acquire() else { panic!("a connection was free") };
    ticket
}

#[test]
fn the_connections_open_when_they_are_needed() {
    let mut pool = pool(0, 2);
    assert_eq!(pool.acquire(), Acquired::Open);
    assert_eq!(pool.release(1, at(0)), Released::Kept);
    assert_eq!(pool.acquire(), Acquired::Connection(1));
    assert_eq!(pool.acquire(), Acquired::Open);
    let ticket = wait(&mut pool);
    assert_eq!(pool.stats(), Stats { open: 2, idle: 0, waiting: 1, acquired: 3 });
    assert_eq!(pool.release(2, at(0)), Released::For(ticket, 2));
    assert_eq!(pool.stats(), Stats { open: 2, idle: 0, waiting: 0, acquired: 4 });
    pool.release(1, at(1));
    pool.release(2, at(2));
    assert_eq!(pool.acquire(), Acquired::Connection(2), "the last one that came back");
    assert_eq!(Options::default(), Options { min: 0, max: 10, idle_timeout: at(300) });
}

#[test]
fn those_who_wait_have_their_order() {
    let mut pool = pool(0, 0);
    assert_eq!(pool.acquire(), Acquired::Open, "one at least");
    let [first, second, third] = [(); 3].map(|()| wait(&mut pool));
    assert!(pool.cancel(second), "its request was aborted");
    assert!(!pool.cancel(second));
    assert_eq!(pool.release(1, at(0)), Released::For(first, 1));
    assert!(!pool.cancel(first), "it has its connection");
    assert_eq!(pool.discard(), Some(third), "it opens another one");
    assert_eq!(pool.stats(), Stats { open: 1, idle: 0, waiting: 0, acquired: 3 });
    assert_eq!(pool.discard(), None);
    assert_eq!(pool.stats().open, 0);
    assert_eq!(pool.acquire(), Acquired::Open);
}

#[test]
fn a_connection_that_nobody_uses_closes() {
    let mut pool = pool(1, 3);
    for _ in 0..3 {
        pool.acquire();
    }
    assert_eq!(pool.next_expiry(), None);
    for connection in 1..=3 {
        pool.release(connection, at(connection.into()));
    }
    assert_eq!(pool.next_expiry(), Some(at(11)));
    assert_eq!(pool.expire(at(10)), []);
    assert_eq!(pool.expire(at(11)), [1]);
    assert_eq!(pool.expire(at(60)), [2], "one stays");
    assert_eq!((pool.next_expiry(), pool.stats().idle), (None, 1));
}

#[test]
fn the_pool_keeps_some_connections_ready() {
    let mut pool = pool(2, 5);
    assert!(pool.reserve() && pool.reserve() && !pool.reserve());
    assert_eq!(pool.release(1, at(0)), Released::Kept);
    assert_eq!(pool.discard(), None, "the other one did not open");
    assert!(pool.reserve() && !pool.reserve());
    assert_eq!(pool.stats(), Stats { open: 2, idle: 1, waiting: 0, acquired: 0 });
    let mut small = Pool::<u32>::new(Options { min: 5, max: 1, idle_timeout: at(1) });
    assert!(small.reserve() && !small.reserve(), "never more than the most");
}

#[test]
fn a_closed_pool_gives_nothing() {
    let mut pool = pool(1, 2);
    assert_eq!((pool.acquire(), pool.acquire()), (Acquired::Open, Acquired::Open));
    let ticket = wait(&mut pool);
    assert_eq!(pool.close(), (vec![], vec![ticket]));
    assert_eq!(pool.release(1, at(0)), Released::Close(1));
    assert_eq!((pool.acquire(), pool.discard(), pool.reserve()), (Acquired::Closed, None, false));
    let mut pool = super::pool::pool(0, 1);
    pool.acquire();
    pool.release(1, at(0));
    assert_eq!(pool.close(), (vec![1], vec![]));
    assert_eq!(pool.stats().open, 0);
}
