//! The times of a connection of a server, and how many of its requests wait for their answer.

/// A connection that has not sent the fields of a request whole after this long is closed.
pub const HEADER_TIMEOUT_MS: u64 = 5_000;
/// A connection with nothing to do for this long is closed.
pub const IDLE_TIMEOUT_MS: u64 = 75_000;
/// The most requests of a connection of HTTP/1.1 that wait for their answer; the ones behind are read
/// once one of them has it. The answers of all of them stay in memory when the client does not read, whatever they
/// measure, so there are few.
pub const MAX_PIPELINED: usize = 16;
/// The bytes that a connection of HTTP/1.1 reads of the requests that wait for the answer to another one.
pub const MAX_AHEAD: usize = 64 << 10;
/// The bytes that wait for a client past which its connection takes no more from it: a client that asks and does not read
/// would fill the memory with its answers. In HTTP/1.1 those of the answers that wait for the one before them count too.
pub const MAX_OUTPUT: usize = 1 << 20;

/// The fewest bytes that a client takes in each idle time while an answer waits for it. One that takes less holds the
/// memory of the answer, and the slowest link that anybody uses takes much more.
pub const MIN_PROGRESS: usize = 8 << 10;

/// The times of the connections of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    /// From the first byte of the fields of a request to the last one.
    pub header_ms: u64,
    /// Without activity.
    pub idle_ms: u64,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts { header_ms: HEADER_TIMEOUT_MS, idle_ms: IDLE_TIMEOUT_MS }
    }
}

impl Timeouts {
    /// When a connection is closed for want of activity: `header_ms` after the first byte of
    /// fields that are not whole yet, `idle_ms` after the last activity otherwise.
    #[must_use]
    pub fn deadline_ms(self, last_activity_ms: u64, partial_since_ms: Option<u64>) -> u64 {
        let idle = last_activity_ms.saturating_add(self.idle_ms);
        match partial_since_ms {
            Some(t) => idle.min(t.saturating_add(self.header_ms)),
            None => idle,
        }
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn deadlines_follow_the_fields_and_the_idle_time() {
        let times = Timeouts::default();
        assert_eq!(times.deadline_ms(1_000, None), 76_000);
        assert_eq!(times.deadline_ms(1_000, Some(500)), 5_500);
        assert_eq!(times.deadline_ms(1_000, Some(200_000)), 76_000);
        assert_eq!(Timeouts { header_ms: 1, idle_ms: 10 }.deadline_ms(5, Some(6)), 7);
    }
}
