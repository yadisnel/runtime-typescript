//! The connections of a core to a database: which ones are free, and who waits for one.
//!
//! The pool opens and closes nothing. It says when to do it, and it takes the time from its caller.

use std::collections::VecDeque;
use std::time::Duration;

/// How many connections a pool has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Those that it keeps when nobody uses them.
    pub min: usize,
    /// Those that it has at most, which is one at least.
    pub max: usize,
    /// How long a connection above `min` waits for a use before it closes.
    pub idle_timeout: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self { min: 0, max: 10, idle_timeout: Duration::from_mins(5) }
    }
}

/// The place of someone who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(i64);

impl Ticket {
    /// The ticket with a number of [`Ticket::number`].
    #[must_use]
    pub fn of(number: i64) -> Self {
        Self(number)
    }

    /// Its number, which no other ticket of the pool has.
    #[must_use]
    pub fn number(self) -> i64 {
        self.0
    }
}

/// What [`Pool::acquire`] gives.
#[derive(Debug, PartialEq, Eq)]
pub enum Acquired<T> {
    /// A connection, which [`Pool::release`] or [`Pool::discard`] gives back.
    Connection(T),
    /// The place for one that the caller opens. When it does not open, [`Pool::discard`] gives the place back.
    Open,
    /// All of them are in use. [`Pool::release`] or [`Pool::discard`] will name this ticket.
    Wait(Ticket),
    /// The pool is closed.
    Closed,
}

/// What to do with a connection that came back.
#[derive(Debug, PartialEq, Eq)]
pub enum Released<T> {
    /// It waits for the next use.
    Kept,
    /// It is for this one, who waited the longest.
    For(Ticket, T),
    /// The pool is closed: close it.
    Close(T),
}

/// What [`Pool::stats`] gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// The connections, with those that are opening.
    pub open: usize,
    /// Those that nobody uses.
    pub idle: usize,
    /// How many wait for one.
    pub waiting: usize,
    /// How many times someone got one.
    pub acquired: u64,
}

/// The connections of a core.
#[derive(Debug)]
pub struct Pool<T> {
    options: Options,
    /// The free ones, from the one that came back the longest time ago, with that time.
    idle: VecDeque<(T, Duration)>,
    used: usize,
    waiters: VecDeque<Ticket>,
    last_ticket: i64,
    acquired: u64,
    is_closed: bool,
}

impl<T> Pool<T> {
    /// A pool without connections.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Self {
            options: Options { max: options.max.max(1), ..options },
            idle: VecDeque::new(),
            used: 0,
            waiters: VecDeque::new(),
            last_ticket: 0,
            acquired: 0,
            is_closed: false,
        }
    }

    /// Asks for a connection. The one that came back last goes first, so that those that are too many get old.
    pub fn acquire(&mut self) -> Acquired<T> {
        if self.is_closed {
            return Acquired::Closed;
        }
        if let Some((connection, _)) = self.idle.pop_back() {
            self.take();
            return Acquired::Connection(connection);
        }
        if self.used < self.options.max {
            self.take();
            return Acquired::Open;
        }
        self.last_ticket += 1;
        let ticket = Ticket(self.last_ticket);
        self.waiters.push_back(ticket);
        Acquired::Wait(ticket)
    }

    fn take(&mut self) {
        self.used += 1;
        self.acquired += 1;
    }

    /// Leaves the wait, as when the signal of the request aborts. It is `false` for a ticket that got its connection,
    /// which its owner still has to give back.
    pub fn cancel(&mut self, ticket: Ticket) -> bool {
        let place = self.waiters.iter().position(|waiter| *waiter == ticket);
        place.and_then(|place| self.waiters.remove(place)).is_some()
    }

    /// Gives a connection back. `now` is the time of any clock that does not go back.
    pub fn release(&mut self, connection: T, now: Duration) -> Released<T> {
        self.used = self.used.saturating_sub(1);
        if self.is_closed {
            return Released::Close(connection);
        }
        if let Some(ticket) = self.waiters.pop_front() {
            self.take();
            return Released::For(ticket, connection);
        }
        self.idle.push_back((connection, now));
        Released::Kept
    }

    /// Gives back the place of a connection that broke or did not open. The one that waited the longest, when there is
    /// one, takes the place and opens another connection.
    pub fn discard(&mut self) -> Option<Ticket> {
        self.used = self.used.saturating_sub(1);
        let ticket = self.waiters.pop_front()?;
        self.take();
        Some(ticket)
    }

    /// Takes a place for a connection that nobody asked for, when there are fewer than `min`. The caller opens it and
    /// gives it to [`Pool::release`].
    pub fn reserve(&mut self) -> bool {
        let is_short = !self.is_closed && self.used + self.idle.len() < self.options.min.min(self.options.max);
        if is_short {
            self.used += 1;
        }
        is_short
    }

    /// The connections to close because nobody used them for too long.
    pub fn expire(&mut self, now: Duration) -> Vec<T> {
        let mut out = Vec::new();
        while self.next_expiry().is_some_and(|expiry| expiry <= now) {
            out.extend(self.idle.pop_front().map(|(connection, _)| connection));
        }
        out
    }

    /// When the next connection is too old, or `None` when none has to close.
    #[must_use]
    pub fn next_expiry(&self) -> Option<Duration> {
        let has_more = self.used + self.idle.len() > self.options.min;
        self.idle.front().filter(|_| has_more).map(|(_, since)| since.saturating_add(self.options.idle_timeout))
    }

    /// Closes the pool: gives the connections to close now and those who wait, who get an error. The connections in use
    /// close when they come back.
    pub fn close(&mut self) -> (Vec<T>, Vec<Ticket>) {
        self.is_closed = true;
        (self.idle.drain(..).map(|(connection, _)| connection).collect(), self.waiters.drain(..).collect())
    }

    /// What the pool has now.
    #[must_use]
    pub fn stats(&self) -> Stats {
        let idle = self.idle.len();
        Stats { open: self.used + idle, idle, waiting: self.waiters.len(), acquired: self.acquired }
    }
}
