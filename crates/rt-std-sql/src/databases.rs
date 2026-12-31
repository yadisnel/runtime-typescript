//! The databases that a core has open: the pool of each one, and its connections by the number that the program knows
//! them by. Nothing here waits: who wants a connection when there is none gets a ticket, and the call that frees one
//! names it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rt_std_net::link::Every;

use crate::failure::Failure;
use crate::held::Held;
use crate::network::Remote;
use crate::pool::{Acquired, Options, Pool, Released, Stats, Ticket};
use crate::sqlite::Config;

/// How the connections of a database open.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    Sqlite(PathBuf, Config),
    Server(Box<Remote>),
}

struct Database {
    target: Target,
    pool: Pool<i64>,
    idle_timeout: Duration,
    /// Closes the connections that nobody uses, while there are some.
    sweeper: Option<Every>,
}

/// A connection that is open.
struct Place {
    /// Nothing while it works.
    held: Option<Held>,
    /// Whether it was free until now: its server may have closed it.
    was_free: bool,
}

#[derive(Default)]
struct Databases {
    last: i64,
    known: BTreeMap<i64, Database>,
    connections: BTreeMap<i64, Place>,
    start: Option<Instant>,
}

thread_local! {
    static OPEN: RefCell<Databases> = RefCell::default();
}

/// What happens to a connection that somebody wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Got {
    /// The connection.
    Connection(i64),
    /// The caller opens another one.
    Open,
    /// The caller waits for this ticket.
    Wait(i64),
}

/// Who gets what was given back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Nobody,
    /// The one with this ticket gets this connection.
    Connection(i64, i64),
    /// The one with this ticket opens another one.
    Open(i64),
}

fn with<T>(database: i64, act: impl FnOnce(&mut Databases, &mut Database) -> T) -> Result<T, Failure> {
    OPEN.with_borrow_mut(|open| {
        let mut one = open.known.remove(&database).ok_or_else(Failure::closed)?;
        let result = act(open, &mut one);
        open.known.insert(database, one);
        Ok(result)
    })
}

pub(crate) fn add(target: Target, options: Options) -> i64 {
    OPEN.with_borrow_mut(|open| {
        open.last += 1;
        open.known.insert(
            open.last,
            Database { target, pool: Pool::new(options), idle_timeout: options.idle_timeout, sweeper: None },
        );
        open.last
    })
}

pub(crate) fn acquire(database: i64) -> Result<Got, Failure> {
    let got = with(database, |open, one| {
        open.expire(one);
        match one.pool.acquire() {
            Acquired::Connection(id) => {
                if let Some(place) = open.connections.get_mut(&id) {
                    place.was_free = true;
                }
                Some(Got::Connection(id))
            }
            Acquired::Open => Some(Got::Open),
            Acquired::Wait(ticket) => Some(Got::Wait(ticket.number())),
            Acquired::Closed => None,
        }
    })?;
    got.ok_or_else(Failure::closed)
}

/// How to open the connection that [`Got::Open`] and [`Next::Open`] ask for.
pub(crate) fn target(database: i64) -> Result<Target, Failure> {
    with(database, |_, one| one.target.clone())
}

/// Whether a database is a file.
pub(crate) fn is_file(database: i64) -> bool {
    with(database, |_, one| matches!(one.target, Target::Sqlite(..))).unwrap_or_default()
}

/// Whether a connection that does nothing now is to a file.
pub(crate) fn has_file(connection: i64) -> bool {
    OPEN.with_borrow(|open| matches!(open.connections.get(&connection), Some(Place { held: Some(Held::File(_)), .. })))
}

/// Keeps a connection that is open and in use, and gives its number.
pub(crate) fn keep(held: Held) -> i64 {
    OPEN.with_borrow_mut(|open| {
        open.last += 1;
        open.connections.insert(open.last, Place { held: Some(held), was_free: false });
        open.last
    })
}

/// Takes a connection to work with it, until [`put_back`], and says whether it was free until now.
pub(crate) fn take(connection: i64) -> Result<(Held, bool), Failure> {
    let taken = OPEN.with_borrow_mut(|open| {
        let place = open.connections.get_mut(&connection)?;
        Some((place.held.take()?, std::mem::take(&mut place.was_free)))
    });
    taken.ok_or_else(Failure::closed)
}

/// Puts back what [`take`] gave, or forgets the connection when it broke or it is left.
pub(crate) fn put_back(connection: i64, held: Option<Held>) {
    OPEN.with_borrow_mut(|open| match (open.connections.get_mut(&connection), held) {
        (Some(place), Some(held)) => place.held = Some(held),
        (Some(_), None) => drop(open.connections.remove(&connection)),
        (None, _) => {}
    });
}

/// Gives a connection back to its pool. One that broke, that works still or that is in a transaction closes, and its
/// place is for the next one.
pub(crate) fn release(database: i64, connection: i64) -> Result<Next, Failure> {
    with(database, |open, one| {
        let held = open.connections.get_mut(&connection);
        let is_whole = held.and_then(|place| place.held.as_mut()).is_some_and(Held::is_free);
        if !is_whole {
            open.connections.remove(&connection);
            return one.pool.discard().map_or(Next::Nobody, |ticket| Next::Open(ticket.number()));
        }
        let next = match one.pool.release(connection, open.now()) {
            Released::Kept => Next::Nobody,
            Released::For(ticket, connection) => Next::Connection(ticket.number(), connection),
            Released::Close(connection) => {
                open.connections.remove(&connection);
                Next::Nobody
            }
        };
        open.expire(one);
        if one.sweeper.is_none() && one.pool.next_expiry().is_some() {
            one.sweeper = Some(Every::new(one.idle_timeout, move || sweep(database)));
        }
        next
    })
}

/// Closes the connections of a database that nobody used for too long, and says whether there will be more.
fn sweep(database: i64) -> bool {
    let goes_on = with(database, |open, one| {
        open.expire(one);
        let goes_on = one.pool.next_expiry().is_some();
        if !goes_on {
            one.sweeper = None;
        }
        goes_on
    });
    goes_on.unwrap_or_default()
}

/// Gives back the place of a connection that did not open.
pub(crate) fn discard(database: i64) -> Result<Next, Failure> {
    with(database, |_, one| one.pool.discard().map_or(Next::Nobody, |ticket| Next::Open(ticket.number())))
}

/// Leaves the wait of a ticket; `false` when it already got what it waited for.
pub(crate) fn cancel(database: i64, ticket: i64) -> Result<bool, Failure> {
    with(database, |_, one| one.pool.cancel(Ticket::of(ticket)))
}

/// Closes a database and gives the tickets of those who wait. Its connections in use close when they come back.
pub(crate) fn close(database: i64) -> Result<Vec<i64>, Failure> {
    with(database, |open, one| {
        one.sweeper = None;
        let (idle, waiting) = one.pool.close();
        for connection in idle {
            open.connections.remove(&connection);
        }
        waiting.into_iter().map(Ticket::number).collect()
    })
}

pub(crate) fn stats(database: i64) -> Result<Stats, Failure> {
    with(database, |_, one| one.pool.stats())
}

/// Closes everything, when the core ends.
pub(crate) fn stop() {
    drop(OPEN.take());
}

impl Databases {
    /// The time since the first use of a database.
    fn now(&mut self) -> Duration {
        self.start.get_or_insert_with(Instant::now).elapsed()
    }

    fn expire(&mut self, one: &mut Database) {
        for connection in one.pool.expire(self.now()) {
            self.connections.remove(&connection);
        }
    }
}
