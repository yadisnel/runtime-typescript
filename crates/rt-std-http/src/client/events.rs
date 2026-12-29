//! The events of an answer (035 FR-005, FR-006).

use std::collections::VecDeque;

use rt_http_proto::sse::{Event, Reader};
use rt_std_net::NetError;

use super::{Body, broken};

/// The events that the body of an answer has.
#[derive(Debug)]
pub struct Events {
    body: Body,
    reader: Reader,
    ready: VecDeque<Event>,
}

impl Events {
    /// The events of a body from its start.
    #[must_use]
    pub fn new(body: Body) -> Self {
        Self { body, reader: Reader::default(), ready: VecDeque::new() }
    }

    /// The time before another connection that the stream asked for last, in milliseconds.
    #[must_use]
    pub fn retry(&self) -> Option<u64> {
        self.reader.retry
    }

    /// The last id that the stream gave, also without an event.
    #[must_use]
    pub fn last_id(&self) -> Option<&str> {
        self.reader.last_id.as_deref()
    }

    /// The next event; nothing at the end of the body, whose last event counts only when an empty line follows it.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection, and `ERR_HTTP_PROTOCOL` for an event that is too large.
    pub async fn next(&mut self) -> Result<Option<Event>, NetError> {
        while self.ready.is_empty() {
            let data = self.body.next().await?;
            if data.is_empty() {
                return Ok(None);
            }
            self.ready.extend(self.reader.feed(&data).map_err(broken)?);
        }
        Ok(self.ready.pop_front())
    }
}
