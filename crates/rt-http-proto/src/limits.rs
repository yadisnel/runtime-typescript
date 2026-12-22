//! The times of a connection of a server (D-035), and how many of its requests wait for their answer.

/// A connection that has not sent the fields of a request whole after this long is closed.
pub const HEADER_TIMEOUT_MS: u64 = 5_000;
/// A connection with nothing to do for this long is closed.
pub const IDLE_TIMEOUT_MS: u64 = 75_000;
/// The most requests of a connection of HTTP/1.1 that wait for their answer; the ones behind are read
/// once one of them has it.
pub const MAX_PIPELINED: usize = 100;

/// When a connection is closed for want of activity: `HEADER_TIMEOUT_MS` after the first byte of
/// fields that are not whole yet, `IDLE_TIMEOUT_MS` after the last activity otherwise.
#[must_use]
pub fn deadline_ms(last_activity_ms: u64, partial_since_ms: Option<u64>) -> u64 {
    let idle = last_activity_ms.saturating_add(IDLE_TIMEOUT_MS);
    match partial_since_ms {
        Some(t) => idle.min(t.saturating_add(HEADER_TIMEOUT_MS)),
        None => idle,
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn deadlines_follow_the_fields_and_the_idle_time() {
        assert_eq!(deadline_ms(1_000, None), 76_000);
        assert_eq!(deadline_ms(1_000, Some(500)), 5_500);
        assert_eq!(deadline_ms(1_000, Some(200_000)), 76_000);
    }
}
