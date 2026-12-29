//! The limits of the server that the project sets (033 FR-003, FR-015; D-035).

use std::cell::Cell;

use rt_abi::lifecycle::DRAIN;
use rt_http_proto::http1;
use rt_http_proto::http2::{self, Rates};
use rt_http_proto::limits::Timeouts;
use rt_http_proto::server::Settings;

/// `limits.request_timeout` of a project that does not set it, in milliseconds.
const REQUEST_MS: u64 = 30_000;

/// `limits.multipart_parts` and `limits.multipart_files` of a project that does not set them.
const PARTS: u64 = 100;
const FILES: u64 = 10;

/// The limits of the bodies that the program reads (033 FR-016), with the sizes in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyLimits {
    /// All of a body.
    pub body: u64,
    /// The parts of a form.
    pub parts: u64,
    /// Those that are files.
    pub files: u64,
    /// Each one of them.
    pub part: u64,
}

thread_local! {
    static CURRENT: Cell<Option<BodyLimits>> = const { Cell::new(None) };
}

impl BodyLimits {
    /// The usual ones with what `value` gives, for bodies of up to `body` bytes.
    fn of(value: impl Fn(&str) -> Option<u64>, body: usize) -> Self {
        let body = u64::try_from(body).unwrap_or(u64::MAX);
        Self {
            body,
            parts: value("limits.multipart_parts").unwrap_or(PARTS),
            files: value("limits.multipart_files").unwrap_or(FILES),
            part: value("limits.multipart_part").unwrap_or(body),
        }
    }

    /// Those of the server of this core; the usual ones outside a server.
    #[must_use]
    pub fn current() -> Self {
        CURRENT.get().unwrap_or_else(|| Limits::default().bodies)
    }

    /// Makes them those of this core.
    pub fn enter(self) {
        CURRENT.set(Some(self));
    }
}

/// The limits of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Those of the connections.
    pub connections: Settings,
    /// Those of what the program reads.
    pub bodies: BodyLimits,
    /// The milliseconds that the program has to answer a request.
    pub request_ms: u64,
    /// The milliseconds that the connections have to finish when the server ends.
    pub drain_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        // A folder may take longer bodies.
        let connections = Settings { holds_large: true, ..Settings::default() };
        let bodies = BodyLimits::of(|_| None, connections.http1.max_body);
        Self { connections, bodies, request_ms: REQUEST_MS, drain_ms: DRAIN.as_secs() * 1_000 }
    }
}

impl Limits {
    /// The usual ones with what `value` gives for the keys of `rt.toml`: the sizes in bytes and the times in
    /// microseconds.
    pub fn of(value: impl Fn(&str) -> Option<u64>) -> Self {
        let usual = Self::default();
        let Settings { http1, http2, timeouts, holds_large } = usual.connections;
        let size = |key, usual| value(key).map_or(usual, |given| usize::try_from(given).unwrap_or(usize::MAX));
        let count = |key, usual| value(key).map_or(usual, |given| u32::try_from(given).unwrap_or(u32::MAX));
        let time = |key, usual| value(key).map_or(usual, |given| given.div_ceil(1_000));
        let rates = Rates {
            resets: count("limits.h2.resets_per_second", http2.rates.resets),
            pings: count("limits.h2.pings_per_second", http2.rates.pings),
            settings: count("limits.h2.settings_per_second", http2.rates.settings),
            window_updates: count("limits.h2.window_updates_per_second", http2.rates.window_updates),
            others: count("limits.h2.other_frames_per_second", http2.rates.others),
        };
        let connections = Settings {
            http1: http1::Limits {
                max_head: size("limits.headers", http1.max_head),
                max_body: size("limits.body", http1.max_body),
                max_fields: size("limits.header_count", http1.max_fields),
            },
            http2: http2::Settings {
                max_concurrent_streams: count("limits.h2_streams", http2.max_concurrent_streams),
                max_header_list: count("limits.headers", http2.max_header_list),
                max_body: size("limits.body", http2.max_body),
                max_fields: size("limits.header_count", http2.max_fields),
                header_table: count("limits.h2.hpack_table", http2.header_table),
                rates,
                ..http2
            },
            timeouts: Timeouts {
                header_ms: time("limits.header_timeout", timeouts.header_ms),
                idle_ms: time("limits.idle_timeout", timeouts.idle_ms),
            },
            holds_large,
        };
        let bodies = BodyLimits::of(&value, connections.http1.max_body);
        let request_ms = time("limits.request_timeout", usual.request_ms);
        Self { connections, bodies, request_ms, drain_ms: time("shutdown.drain", usual.drain_ms) }
    }
}
