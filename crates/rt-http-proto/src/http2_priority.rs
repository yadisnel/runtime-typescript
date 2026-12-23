//! The priorities of the answers of HTTP/2 (RFC 9218): what a client asks with the field `priority` or with
//! `PRIORITY_UPDATE`, and the order in which the data goes when the windows do not let all of it go.

use std::collections::VecDeque;

use super::{ConnError, Connection, Frame, Stream, code, u32_at};

/// The field that a request, or its answer, says its priority with.
pub(super) const PRIORITY: &str = "priority";
const DEFAULT_URGENCY: u8 = 3;
const LAST_URGENCY: u8 = 7;

/// The priority of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Priority {
    /// From 0, the most urgent, to 7.
    urgency: u8,
    /// Whether the client can use a part of the answer: then it goes at the same time as others.
    incremental: bool,
}

impl Default for Priority {
    fn default() -> Priority {
        Priority { urgency: DEFAULT_URGENCY, incremental: false }
    }
}

impl Priority {
    /// This priority with what `value` changes, a dictionary of structured fields (RFC 9651) with `u` and `i`. What is
    /// not one of the two, or has another type, changes nothing.
    pub(super) fn with(mut self, value: &str) -> Priority {
        for item in value.split(',') {
            let item = item.split(';').next().unwrap_or_default().trim_matches([' ', '\t']);
            match item.split_once('=').unwrap_or((item, "?1")) {
                ("u", urgency) => {
                    let urgency = urgency.parse().ok().filter(|urgency| *urgency <= LAST_URGENCY);
                    self.urgency = urgency.unwrap_or(self.urgency);
                }
                ("i", "?1") => self.incremental = true,
                ("i", "?0") => self.incremental = false,
                _ => {}
            }
        }
        self
    }

    /// The priority that the field of `headers` asks for.
    pub(super) fn of(headers: &[(String, String)]) -> Priority {
        let asked = headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case(PRIORITY));
        asked.fold(Priority::default(), |priority, (_, value)| priority.with(value))
    }
}

impl Connection {
    /// `PRIORITY_UPDATE` (RFC 9218, section 7.1): the priority of a stream, which may not have come yet.
    pub(super) fn on_priority_update(&mut self, f: &Frame<'_>) -> Result<(), ConnError> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        let Some((id, value)) = f.payload.split_first_chunk::<4>() else {
            return Err(code::FRAME_SIZE_ERROR);
        };
        let id = u32_at(id) & 0x7fff_ffff;
        if id.is_multiple_of(2) {
            return Err(code::PROTOCOL_ERROR);
        }
        // A client says each time the whole priority.
        let priority = Priority::default().with(&String::from_utf8_lossy(value));
        if let Some(stream) = self.streams.get_mut(&id) {
            stream.priority = priority;
        } else if id > self.last_stream {
            self.early.retain(|(early, _)| *early != id);
            if self.early.len() == self.settings.max_concurrent_streams as usize {
                self.early.pop_front();
            }
            self.early.push_back((id, priority));
        }
        Ok(())
    }

    /// The priority that came before the stream `id`, which opens: it goes before that of its field.
    pub(super) fn early_priority(&mut self, id: u32) -> Option<Priority> {
        let found =
            self.early.iter().find(|(early, _)| *early == id).map(|(_, priority)| *priority);
        self.early.retain(|(early, _)| *early > id);
        found
    }

    /// The streams with something to send, in groups of the same urgency from the first one that goes. The ones of the
    /// first list of a group go whole one after another, and then those of the second one share the window.
    pub(super) fn turns(&self) -> Vec<(Vec<u32>, VecDeque<u32>)> {
        let sends = |stream: &Stream| !stream.pending.is_empty() || stream.end_after;
        let of = |urgency, incremental| {
            let is_one = move |stream: &Stream| {
                stream.priority == Priority { urgency, incremental } && sends(stream)
            };
            self.streams.iter().filter(move |(_, stream)| is_one(stream)).map(|(id, _)| *id)
        };
        let groups = (0..=LAST_URGENCY).map(|urgency| {
            let mut shared: Vec<u32> = of(urgency, true).collect();
            // It goes on after the last one that had its turn.
            let next = shared.partition_point(|id| *id <= self.last_turn);
            shared.rotate_left(next);
            (of(urgency, false).collect(), shared.into())
        });
        groups.collect()
    }
}
