//! Answers whose body the connection does not hold, such as the bytes of a file (033 FR-009). In HTTP/1.1 the server
//! writes them to the socket itself when their turn comes, with `sendfile`. In HTTP/2 they go in frames, so the
//! connection asks for a piece each time that the client has taken the one before.

use super::{Conn, Progress, Wire};
use crate::fields::Answer;
use crate::server1::encode_head;

/// The most bytes of a piece in HTTP/2.
const PIECE: u64 = 64 << 10;

/// A part of a body that the connection asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// The request.
    pub id: u32,
    /// Where the part begins in the body.
    pub offset: u64,
    /// How many bytes it has.
    pub length: u64,
    /// The server writes it to the socket and says so with [`Conn::written`]; otherwise it goes to [`Conn::give`].
    pub is_raw: bool,
}

/// What is left of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rest {
    offset: u64,
    end: u64,
}

impl Rest {
    fn part(self, id: u32, is_raw: bool) -> Part {
        let length = self.end - self.offset;
        Part {
            id,
            offset: self.offset,
            length: if is_raw { length } else { length.min(PIECE) },
            is_raw,
        }
    }

    /// Goes on `bytes`; whether that was all.
    fn advance(&mut self, bytes: u64) -> bool {
        self.offset = self.offset.saturating_add(bytes).min(self.end);
        self.offset == self.end
    }
}

impl Conn {
    /// Answers request `id` with a body of `length` bytes that the server has somewhere else, and that
    /// [`part`](Self::part) asks for; whether it asks for any. The answer to a `HEAD` has the length and asks for
    /// nothing.
    pub fn respond_apart(
        &mut self,
        id: u32,
        status: u16,
        headers: &[(String, String)],
        length: u64,
    ) -> bool {
        let rest = Rest { offset: 0, end: length };
        let len = usize::try_from(length).unwrap_or(usize::MAX);
        let mut has_body = false;
        self.with_h2(|h2| {
            has_body = h2.start_whole(id, status, headers, len)?;
            Ok(())
        });
        if has_body {
            self.apart.insert(id, rest);
        }
        self.with_slot(id, |slot| {
            if slot.progress != Progress::Waiting {
                return;
            }
            let answer = Answer::new(status, headers, slot.asked.head, Some(len));
            slot.asked.close |= answer.close;
            slot.bytes.extend(encode_head(&answer, slot.asked, false));
            has_body = answer.has_body && length > 0;
            slot.progress = if has_body { Progress::Apart(rest) } else { Progress::Done };
        });
        has_body
    }

    /// The part of a body that goes next, once the server has written the [`output`](Self::take_output).
    pub fn part(&mut self) -> Option<Part> {
        match &self.wire {
            Wire::Undecided(_) | Wire::Switched(_) => None,
            Wire::Http1(h1) => {
                let id = *h1.order.front().filter(|_| self.out.is_empty())?;
                match h1.slots.get(&id)?.progress {
                    Progress::Apart(rest) => Some(rest.part(id, true)),
                    _ => None,
                }
            }
            Wire::Http2(h2) => {
                self.apart.retain(|id, _| h2.is_sending(*id));
                let after = self.apart.range(self.last_apart.saturating_add(1)..);
                // One after the other, so that a long body does not hold the rest.
                let mut turns = after.chain(self.apart.range(..=self.last_apart));
                let (&id, rest) = turns.find(|(id, _)| h2.pending(**id) == 0)?;
                self.last_apart = id;
                Some(rest.part(id, false))
            }
        }
    }

    /// Sends `bytes`, the part of the body of `id` that the connection asked for.
    pub fn give(&mut self, id: u32, bytes: &[u8]) {
        let Some(rest) = self.apart.get_mut(&id) else { return };
        let is_all = rest.advance(bytes.len() as u64);
        if is_all {
            self.apart.remove(&id);
        }
        self.with_h2(|h2| h2.send_data(id, bytes, is_all));
    }

    /// Notes that the server wrote to the socket `bytes` bytes of the part of `id` that the connection asked for.
    pub fn written(&mut self, id: u32, bytes: u64) {
        self.with_slot(id, |slot| {
            if let Progress::Apart(rest) = &mut slot.progress
                && rest.advance(bytes)
            {
                slot.progress = Progress::Done;
            }
        });
    }

    /// Ends the answer to `id` before the end of its body, which the server cannot read. The client sees that it is not
    /// whole: HTTP/2 resets the stream, and HTTP/1.1 closes the connection.
    pub fn cut(&mut self, id: u32) {
        self.apart.remove(&id);
        self.with_h2(|h2| {
            h2.cut(id);
            Ok(())
        });
        if let Wire::Http1(h1) = &mut self.wire
            && h1.slots.contains_key(&id)
        {
            h1.order.clear();
            h1.slots.clear();
            self.closing = true;
        }
    }
}

#[cfg(test)]
#[path = "server_apart_tests.rs"]
mod tests;
