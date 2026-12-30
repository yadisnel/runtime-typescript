//! The numbers of the requests of a core (033 FR-012). `std/metrics/server.ts` reads them for the metrics of 053 when they
//! are exported, so a request costs only its own additions.

use std::cell::RefCell;
use std::collections::BTreeMap;

use rt_abi::calls::Answer;
use rt_http_proto::http2::Abuse;

/// The microseconds up to which each bucket of the times has requests; one more bucket has the slower ones.
pub const LIMITS_MICROS: [u64; 18] = [
    100, 250, 500, 1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000, 500_000, 1_000_000, 2_500_000,
    5_000_000, 10_000_000, 30_000_000, 60_000_000,
];
const BUCKETS: usize = LIMITS_MICROS.len() + 1;
/// The classes of the statuses, from 1xx to 5xx.
const CLASSES: usize = 5;
/// The methods with a label of their own: those of RFC 9110 and the PATCH of RFC 5789. A client writes any other one, and
/// each would be one more series.
const METHODS: [&str; 9] = ["CONNECT", "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "TRACE"];
/// The label of the rest, as the semantic conventions of OpenTelemetry have it.
const OTHER: &str = "_OTHER";

/// The numbers of the requests of a route with a method.
#[derive(Clone, Copy, Debug, Default)]
struct Numbers {
    classes: [u64; CLASSES],
    /// The bytes of the bodies of the answers.
    bytes: u64,
    /// The time of all of them.
    micros: u64,
    in_bucket: [u64; BUCKETS],
}

/// What is open while something lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A connection of HTTP/1.
    Http1,
    /// A connection of HTTP/2.
    Http2,
    /// A request of a connection of HTTP/2.
    Stream,
}

/// The numbers of a core.
#[derive(Clone, Debug, Default)]
pub struct Traffic {
    routes: BTreeMap<String, BTreeMap<&'static str, Numbers>>,
    /// How many there are of each [`Kind`].
    open: [u64; 3],
    /// How many there were of each [`Abuse`].
    abuses: [u64; Abuse::COUNT],
}

thread_local! {
    static TRAFFIC: RefCell<Traffic> = RefCell::default();
}

impl Traffic {
    /// Counts a request that has ended: the pattern of its route, empty without one, its method, the status of its answer,
    /// the bytes of its body and the microseconds that it took.
    pub fn count(&mut self, route: &str, method: &str, status: u16, bytes: u64, micros: u32) {
        let method = METHODS.into_iter().find(|known| *known == method).unwrap_or(OTHER);
        if !self.routes.contains_key(route) {
            self.routes.insert(route.to_owned(), BTreeMap::new());
        }
        let Some(numbers) = self.routes.get_mut(route).map(|methods| methods.entry(method).or_default()) else {
            return;
        };
        numbers.classes[usize::from(status / 100).clamp(1, CLASSES) - 1] += 1;
        numbers.bytes += bytes;
        numbers.micros += u64::from(micros);
        numbers.in_bucket[LIMITS_MICROS.partition_point(|limit| *limit < u64::from(micros))] += 1;
    }

    /// Counts `count` abuses of a client of HTTP/2 (033 FR-015).
    pub fn abuse(&mut self, abuse: Abuse, count: usize) {
        self.abuses[abuse as usize] += count as u64;
    }

    /// The numbers, for the program: how many limits the buckets have and which; the connections of HTTP/1 and of HTTP/2 and
    /// the streams that are open; the abuses of each kind; and how many rows follow. A row has the classes of the statuses, the bytes, the
    /// microseconds and the buckets, and in the texts its route and its method.
    #[must_use]
    pub fn answer(&self) -> Answer {
        let rows = || self.routes.iter().flat_map(|(route, methods)| methods.iter().map(move |own| (route, own)));
        let mut numbers = vec![LIMITS_MICROS.len() as u64];
        numbers.extend(LIMITS_MICROS);
        numbers.extend(self.open);
        numbers.extend(self.abuses);
        numbers.push(rows().count() as u64);
        let mut texts = Vec::new();
        for (route, (method, own)) in rows() {
            texts.extend([route.clone(), (*method).to_owned()]);
            numbers.extend(own.classes);
            numbers.extend([own.bytes, own.micros]);
            numbers.extend(own.in_bucket);
        }
        let numbers = numbers.into_iter().map(|number| i64::try_from(number).unwrap_or(i64::MAX)).collect();
        Answer { numbers, texts, ..Answer::default() }
    }
}

/// The numbers of this core.
#[must_use]
pub fn current() -> Answer {
    TRAFFIC.with_borrow(Traffic::answer)
}

/// Counts a request of this core, as [`Traffic::count`].
pub fn count(route: &str, method: &str, status: u16, bytes: u64, micros: u32) {
    TRAFFIC.with_borrow_mut(|traffic| traffic.count(route, method, status, bytes, micros));
}

/// Counts abuses in this core, as [`Traffic::abuse`].
pub fn abuse(abuse: Abuse, count: usize) {
    TRAFFIC.with_borrow_mut(|traffic| traffic.abuse(abuse, count));
}

/// Something of this core that is open while this value lives.
#[derive(Debug)]
pub struct Open(Kind);

impl Open {
    /// Counts one more.
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        TRAFFIC.with_borrow_mut(|traffic| traffic.open[kind as usize] += 1);
        Self(kind)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // The core may end with something open, when its numbers have gone.
        let _ = TRAFFIC.try_with(|traffic| traffic.borrow_mut().open[self.0 as usize] -= 1);
    }
}
