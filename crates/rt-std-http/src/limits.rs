//! The limits of the server that the project sets (033 FR-003, FR-015; D-035).

use rt_abi::lifecycle::DRAIN;
use rt_http_proto::http1;
use rt_http_proto::http2::{self, Rates};
use rt_http_proto::limits::Timeouts;
use rt_http_proto::server::Settings;

/// `limits.request_timeout` of a project that does not set it, in milliseconds.
const REQUEST_MS: u64 = 30_000;

/// The limits of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Those of the connections.
    pub connections: Settings,
    /// The milliseconds that the program has to answer a request.
    pub request_ms: u64,
    /// The milliseconds that the connections have to finish when the server ends.
    pub drain_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { connections: Settings::default(), request_ms: REQUEST_MS, drain_ms: DRAIN.as_secs() * 1_000 }
    }
}

impl Limits {
    /// The usual ones with what `value` gives for the keys of `rt.toml`: the sizes in bytes and the times in
    /// microseconds.
    pub fn of(value: impl Fn(&str) -> Option<u64>) -> Self {
        let usual = Self::default();
        let Settings { http1, http2, timeouts } = usual.connections;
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
        };
        let request_ms = time("limits.request_timeout", usual.request_ms);
        Self { connections, request_ms, drain_ms: time("shutdown.drain", usual.drain_ms) }
    }
}
