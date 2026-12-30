//! The databases that a core has open: the pool of each one, and its connections by the number that the program knows
//! them by. Nothing here waits: who wants a connection when there is none gets a ticket, and the call that frees one
//! names it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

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
}

#[derive(Default)]
struct Databases {
    last: i64,
    known: BTreeMap<i64, Database>,
    /// The connections; one that works now has nothing here.
    connections: BTreeMap<i64, Option<Held>>,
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
        open.known.insert(open.last, Database { target, pool: Pool::new(options) });
        open.last
    })
}

pub(crate) fn acquire(database: i64) -> Result<Got, Failure> {
    let got = with(database, |open, one| {
        open.expire(one);
        match one.pool.acquire() {
            Acquired::Connection(id) => Some(Got::Connection(id)),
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
    OPEN.with_borrow(|open| matches!(open.connections.get(&connection), Some(Some(Held::File(_)))))
}

/// Keeps a connection that is open and in use, and gives its number.
pub(crate) fn keep(held: Held) -> i64 {
    OPEN.with_borrow_mut(|open| {
        open.last += 1;
        open.connections.insert(open.last, Some(held));
        open.last
    })
}

/// Takes a connection to work with it, until [`put_back`].
pub(crate) fn take(connection: i64) -> Result<Held, Failure> {
    let held = OPEN.with_borrow_mut(|open| open.connections.get_mut(&connection).and_then(Option::take));
    held.ok_or_else(Failure::closed)
}

/// Puts back what [`take`] gave, or forgets the connection when it broke or it is left.
pub(crate) fn put_back(connection: i64, held: Option<Held>) {
    OPEN.with_borrow_mut(|open| match (open.connections.get_mut(&connection), held) {
        (Some(place), Some(held)) => *place = Some(held),
        (Some(_), None) => drop(open.connections.remove(&connection)),
        (None, _) => {}
    });
}

/// Gives a connection back to its pool. One that broke, that works still or that is in a transaction closes, and its
/// place is for the next one.
pub(crate) fn release(database: i64, connection: i64) -> Result<Next, Failure> {
    with(database, |open, one| {
        let held = open.connections.get_mut(&connection);
        let is_whole = held.and_then(Option::as_mut).is_some_and(Held::is_free);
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
        next
    })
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
    fn now(&mut self) -> std::time::Duration {
        self.start.get_or_insert_with(Instant::now).elapsed()
    }

    fn expire(&mut self, one: &mut Database) {
        for connection in one.pool.expire(self.now()) {
            self.connections.remove(&connection);
        }
    }
}
