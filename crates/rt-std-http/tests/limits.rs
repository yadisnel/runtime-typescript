//! The limits that the project sets for its server (033 FR-003, FR-015).

use rt_std_http::limits::{BodyLimits, Limits};

#[test]
fn a_project_without_limits_has_those_of_the_decision() {
    let limits = Limits::of(|_| None);
    assert_eq!(limits, Limits::default());
    let connections = limits.connections;
    assert_eq!((connections.http1.max_body, connections.http1.max_head), (1 << 20, 64 << 10));
    assert_eq!((connections.http1.max_fields, connections.http2.max_concurrent_streams), (100, 100));
    let times = (connections.timeouts.header_ms, connections.timeouts.idle_ms, limits.request_ms);
    assert_eq!(times, (5_000, 75_000, 30_000));
    assert_eq!(limits.bodies, BodyLimits { body: 1 << 20, parts: 100, files: 10, part: 1 << 20 });
    assert_eq!(limits.drain_ms, 30_000);
}

#[test]
fn each_key_changes_its_limit() {
    let keys = [
        "body",
        "headers",
        "header_count",
        "h2_streams",
        "header_timeout",
        "idle_timeout",
        "request_timeout",
        "h2.resets_per_second",
        "h2.pings_per_second",
        "h2.settings_per_second",
        "h2.window_updates_per_second",
        "h2.other_frames_per_second",
        "h2.hpack_table",
        "multipart_parts",
        "multipart_files",
        "multipart_part",
    ];
    // The place of the key, in thousands, so that the times are whole milliseconds.
    let value = |key: &str| {
        let at = keys.iter().position(|own| key.strip_prefix("limits.") == Some(own))?;
        u64::try_from((at + 1) * 1_000).ok()
    };
    let limits = Limits::of(value);
    let (http1, http2) = (limits.connections.http1, limits.connections.http2);
    assert_eq!((http1.max_body, http1.max_head, http1.max_fields), (1_000, 2_000, 3_000));
    assert_eq!((http2.max_body, http2.max_header_list, http2.max_fields), (1_000, 2_000, 3_000));
    assert_eq!(http2.max_concurrent_streams, 4_000);
    let timeouts = limits.connections.timeouts;
    assert_eq!((timeouts.header_ms, timeouts.idle_ms, limits.request_ms), (5, 6, 7));
    let rates = http2.rates;
    assert_eq!((rates.resets, rates.pings, rates.settings), (8_000, 9_000, 10_000));
    assert_eq!((rates.window_updates, rates.others, http2.header_table), (11_000, 12_000, 13_000));
    assert_eq!(limits.bodies, BodyLimits { body: 1_000, parts: 14_000, files: 15_000, part: 16_000 });
}

#[test]
fn a_part_of_a_form_may_be_all_of_the_body() {
    let limits = Limits::of(|key| (key == "limits.body").then_some(5_000));
    assert_eq!((limits.bodies.body, limits.bodies.part), (5_000, 5_000));
}

#[test]
fn the_time_to_finish_is_of_the_end_of_the_server() {
    let limits = Limits::of(|key| (key == "shutdown.drain").then_some(5_000_000));
    assert_eq!(limits, Limits { drain_ms: 5_000, ..Limits::default() });
}

#[test]
fn a_limit_above_what_the_protocol_counts_is_the_largest() {
    let limits = Limits::of(|_| Some(u64::MAX));
    assert_eq!(limits.connections.http2.max_concurrent_streams, u32::MAX);
    assert_eq!(limits.connections.http1.max_body, usize::MAX);
}
