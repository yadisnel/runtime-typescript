//! What a client of HTTP/2 may make the server do for nothing: a budget for each second of the frames that
//! cost the server more than the client, and the time that an answer waits for a client that does not read it.

use super::{Connection, Event, Stream, code};
use crate::limits::MIN_PROGRESS;

const MS_PER_SECOND: u64 = 1_000;
/// The updates of the windows that a client may send for each frame of data: one for the stream and one for the
/// connection.
const UPDATES_PER_DATA: u32 = 2;

/// How many frames of each kind a client may send in a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    /// Streams that end with a reset, of the client or for an error of it (CVE-2023-44487, CVE-2025-8671), and requests
    /// whose fields pass their limit.
    pub resets: u32,
    /// PING.
    pub pings: u32,
    /// SETTINGS.
    pub settings: u32,
    /// `WINDOW_UPDATE`, besides two for each frame of data that the server sent.
    pub window_updates: u32,
    /// Those that change nothing: PRIORITY, `PRIORITY_UPDATE`, unknown types and DATA without data or end.
    pub others: u32,
}

impl Default for Rates {
    fn default() -> Rates {
        Rates { resets: 100, pings: 10, settings: 10, window_updates: 1_000, others: 100 }
    }
}

/// Why the server ended a connection, or a stream of it for [`Abuse::Stalls`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abuse {
    /// More resets than [`Rates::resets`].
    Resets,
    /// More than [`Rates::pings`].
    Pings,
    /// More than [`Rates::settings`].
    Settings,
    /// More than [`Rates::window_updates`].
    WindowUpdates,
    /// More than [`Rates::others`].
    Others,
    /// A list of fields that goes on past its limit in CONTINUATION frames.
    Continuations,
    /// A list of fields that HPACK cannot decode, or that asks for a larger table than the limit, or more lists past
    /// their limit than [`Rates::resets`].
    Fields,
    /// An answer that waited for a window longer than the idle time ([`Connection::reset_stalled`]). It ends its stream
    /// alone, so [`Connection::abuse`] does not give it.
    Stalls,
}

impl Abuse {
    /// How many there are.
    pub const COUNT: usize = Abuse::Stalls as usize + 1;
}

/// Since when some data waits for a client that does not open its window, and what has gone meanwhile.
#[derive(Debug, Default)]
pub(super) struct Stall {
    since_ms: Option<u64>,
    sent: usize,
}

impl Stall {
    pub(super) fn begin(&mut self, now_ms: u64) {
        if self.since_ms.is_none() {
            *self = Stall { since_ms: Some(now_ms), sent: 0 };
        }
    }

    /// Notes data that went. A few bytes do not end the wait: a client could open its window one by one for ever.
    pub(super) fn send(&mut self, bytes: usize) {
        self.sent = self.sent.saturating_add(bytes);
        if self.sent >= MIN_PROGRESS {
            *self = Stall::default();
        }
    }

    fn is_since(&self, since_ms: u64) -> bool {
        self.since_ms.is_some_and(|at| at <= since_ms)
    }
}

/// The frames that a client may still send: a second of them, which comes back as the time passes.
#[derive(Debug)]
pub(super) struct Budget {
    rates: [u64; 5],
    /// What is left of each one, in thousandths of a frame.
    left: [u64; 5],
    now_ms: u64,
    /// The updates of windows that the data sent gives.
    updates: u32,
    /// The abuse that ended the connection.
    pub(super) abuse: Option<Abuse>,
}

impl Budget {
    pub(super) fn new(rates: Rates) -> Budget {
        let Rates { resets, pings, settings, window_updates, others } = rates;
        let rates = [resets, pings, settings, window_updates, others].map(u64::from);
        Budget {
            rates,
            left: rates.map(|rate| rate * MS_PER_SECOND),
            now_ms: 0,
            updates: 0,
            abuse: None,
        }
    }

    /// Takes one of the resets for a request whose fields pass their limit, or notes the abuse when none is left.
    pub(super) fn spend_fields(&mut self) {
        self.take(Abuse::Resets, Abuse::Fields);
    }

    /// Takes one of `kind`, or notes the abuse when none is left.
    pub(super) fn spend(&mut self, kind: Abuse) {
        if kind == Abuse::WindowUpdates && self.updates > 0 {
            self.updates -= 1;
            return;
        }
        self.take(kind, kind);
    }

    /// Takes one from what is left of `from`, or notes the abuse `kind`.
    fn take(&mut self, from: Abuse, kind: Abuse) {
        let left = self.left.get_mut(from as usize);
        match left.and_then(|left| left.checked_sub(MS_PER_SECOND).map(|after| *left = after)) {
            Some(()) => {}
            None => self.abuse = self.abuse.or(Some(kind)),
        }
    }

    /// Notes a frame of data that the server sent.
    pub(super) fn sent_data(&mut self) {
        self.updates = self.updates.saturating_add(UPDATES_PER_DATA);
    }
}

impl Connection {
    /// Tells the connection the time, before the bytes that came and the answers that are given at it.
    pub fn set_time(&mut self, now_ms: u64) {
        let budget = &mut self.budget;
        let passed = now_ms.saturating_sub(budget.now_ms);
        budget.now_ms = budget.now_ms.max(now_ms);
        for (left, rate) in budget.left.iter_mut().zip(budget.rates) {
            *left = left.saturating_add(rate.saturating_mul(passed)).min(rate * MS_PER_SECOND);
        }
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.budget.now_ms
    }

    /// The abuse for which the server ended the connection, if that was why.
    #[must_use]
    pub fn abuse(&self) -> Option<Abuse> {
        self.budget.abuse
    }

    /// Since when an answer waits for a client that does not open its window; the oldest one.
    #[must_use]
    pub fn stalled_since_ms(&self) -> Option<u64> {
        let own = self.streams.values().map(|stream| &stream.stall);
        own.chain([&self.stall]).filter_map(|stall| stall.since_ms).min()
    }

    /// Resets the streams whose answers wait for the client since `since_ms` or before.
    pub fn reset_stalled(&mut self, since_ms: u64) -> Vec<Event> {
        let is_whole = self.stall.is_since(since_ms);
        let is_old = |stream: &Stream| {
            stream.stall.is_since(since_ms) || is_whole && stream.waits_for_connection()
        };
        let old: Vec<u32> =
            self.streams.iter().filter(|(_, stream)| is_old(stream)).map(|(id, _)| *id).collect();
        let mut events = Vec::new();
        for stream in old {
            self.end_with(stream, code::CANCEL, &mut events);
        }
        if is_whole {
            self.stall = Stall::default();
        }
        events
    }
}
