//! Uploads of any length: a small one goes whole, and a large one in parts with several on their way at the same time.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::answer::Refusal;

/// An object of more bytes goes in parts, and each one has as many.
pub const PART: usize = 16 << 20;
/// How many parts an upload has at most.
const MOST_PARTS: u32 = 10_000;
/// After so many parts the next ones are twice as long, so an upload whose length is not known fits in the 10,000 parts.
const SAME_SIZE: u32 = 1_000;
/// How many parts are on their way at the same time.
const IN_FLIGHT: usize = 4;
/// How many times a request goes.
pub(crate) const ATTEMPTS: u32 = 4;
/// The wait before the second time. Each other one is twice as long.
const FIRST_WAIT_MS: u32 = 200;

/// What the core does. Each one but [`Action::Fail`] has its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Upload the whole object after a wait in milliseconds, and call [`Upload::finished`].
    Put {
        /// The object.
        body: Arc<Vec<u8>>,
        /// The wait.
        wait: u32,
    },
    /// Start the upload after a wait, and call [`Upload::created`].
    Create {
        /// The wait.
        wait: u32,
    },
    /// Upload a part after a wait, and call [`Upload::uploaded`].
    Part {
        /// The identifier of the upload.
        upload: String,
        /// The number of the part, from 1.
        number: u32,
        /// Its bytes, which the upload keeps too, in case that they have to go again.
        body: Arc<Vec<u8>>,
        /// The wait.
        wait: u32,
    },
    /// End the upload after a wait, and call [`Upload::finished`].
    Complete {
        /// The identifier of the upload.
        upload: String,
        /// The number and the tag of each part.
        parts: Vec<(u32, String)>,
        /// The wait.
        wait: u32,
    },
    /// Throw away the upload. Its answer changes nothing.
    Abort {
        /// The identifier of the upload.
        upload: String,
    },
}

/// How an upload is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// It goes on.
    Open,
    /// It ended, with the tag of the object.
    Done(String),
    /// It failed. Nothing is left in the server once [`Action::Abort`] is done.
    Failed(Refusal),
}

/// The step that waits for its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Nothing went yet.
    Start,
    Creating,
    Parts,
    Ending,
}

/// A part on its way.
#[derive(Debug)]
struct Sent {
    body: Arc<Vec<u8>>,
    attempts: u32,
}

/// An upload.
#[derive(Debug)]
pub struct Upload {
    step: Step,
    state: State,
    /// The bytes that are in no part.
    buffer: Vec<u8>,
    /// The object that goes whole.
    whole: Arc<Vec<u8>>,
    has_all: bool,
    /// Whether the length of the object is known, and that of its parts then.
    is_known: bool,
    part: usize,
    id: String,
    /// The number of the last part.
    last: u32,
    sent: BTreeMap<u32, Sent>,
    tags: BTreeMap<u32, String>,
    /// How many times the step went, for the ones that are not a part.
    attempts: u32,
    actions: Vec<Action>,
}

/// The milliseconds before a request goes for the time `attempts`.
pub(crate) fn wait(attempts: u32) -> u32 {
    if attempts <= 1 { 0 } else { FIRST_WAIT_MS << (attempts - 2) }
}

impl Upload {
    /// A new upload. `size` is its length when it is known.
    #[must_use]
    pub fn new(size: Option<u64>) -> Self {
        // A known length decides that of the parts, so all of them are equal, as R2 asks for.
        let least = size.unwrap_or(0).div_ceil(u64::from(MOST_PARTS));
        Self {
            step: Step::Start,
            state: State::Open,
            buffer: Vec::new(),
            whole: Arc::default(),
            has_all: false,
            is_known: size.is_some(),
            part: usize::try_from(least).unwrap_or(usize::MAX).max(PART),
            id: String::new(),
            last: 0,
            sent: BTreeMap::new(),
            tags: BTreeMap::new(),
            attempts: 0,
            actions: Vec::new(),
        }
    }

    /// How the upload is.
    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Whether more bytes are wanted now. A program that sends them only then keeps five parts in memory at most.
    #[must_use]
    pub fn wants_more(&self) -> bool {
        self.state == State::Open && !self.has_all && self.buffer.len() < self.next_length()
    }

    /// The length of the next part.
    fn next_length(&self) -> usize {
        if self.is_known { self.part } else { PART << (self.last / SAME_SIZE) }
    }

    /// Adds bytes of the object.
    pub fn write(&mut self, bytes: &[u8]) {
        if self.state == State::Open && !self.has_all {
            self.buffer.extend_from_slice(bytes);
            self.go_on();
        }
    }

    /// Says that there are no more bytes.
    pub fn end(&mut self) {
        if self.state == State::Open && !self.has_all {
            self.has_all = true;
            self.go_on();
        }
    }

    /// Stops an upload whose bytes are not going to come.
    pub fn cancel(&mut self, reason: Refusal) {
        if self.state == State::Open {
            self.fail(reason);
        }
    }

    /// What to do now.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    fn go_on(&mut self) {
        match self.step {
            Step::Start if self.buffer.len() > PART => self.enter(Step::Creating),
            Step::Start if self.has_all => {
                self.whole = Arc::new(std::mem::take(&mut self.buffer));
                self.enter(Step::Ending);
            }
            Step::Parts => {
                while self.sent.len() < IN_FLIGHT && self.has_part() {
                    let length = self.next_length().min(self.buffer.len());
                    let rest = self.buffer.split_off(length);
                    let body = std::mem::replace(&mut self.buffer, rest);
                    self.last += 1;
                    self.sent.insert(self.last, Sent { body: Arc::new(body), attempts: 0 });
                    self.send_part(self.last);
                }
                if self.has_all && self.sent.is_empty() && self.buffer.is_empty() {
                    self.enter(Step::Ending);
                }
            }
            _ => {}
        }
    }

    fn has_part(&self) -> bool {
        self.buffer.len() >= self.next_length() || (self.has_all && !self.buffer.is_empty())
    }

    fn enter(&mut self, step: Step) {
        self.step = step;
        self.attempts = 0;
        self.send_step();
    }

    /// Sends the request of the step, for the first time or again.
    fn send_step(&mut self) {
        self.attempts += 1;
        let wait = wait(self.attempts);
        let action = if self.step == Step::Creating {
            Action::Create { wait }
        } else if self.id.is_empty() {
            Action::Put { body: Arc::clone(&self.whole), wait }
        } else {
            let parts = self.tags.iter().map(|(number, tag)| (*number, tag.clone())).collect();
            Action::Complete { upload: self.id.clone(), parts, wait }
        };
        self.actions.push(action);
    }

    fn send_part(&mut self, number: u32) {
        let upload = self.id.clone();
        if let Some(sent) = self.sent.get_mut(&number) {
            sent.attempts += 1;
            self.actions.push(Action::Part { upload, number, body: Arc::clone(&sent.body), wait: wait(sent.attempts) });
        }
    }

    /// The answer to [`Action::Create`]: the identifier of the upload.
    pub fn created(&mut self, answer: Result<String, Refusal>) {
        match answer {
            // The upload ended while the server was creating it.
            Ok(upload) if self.state != State::Open => self.actions.push(Action::Abort { upload }),
            Ok(upload) if self.step == Step::Creating => {
                self.id = upload;
                self.step = Step::Parts;
                self.go_on();
            }
            Ok(_) => {}
            Err(refusal) => self.retry_step(refusal),
        }
    }

    /// The answer to [`Action::Part`]: the tag of the part.
    pub fn uploaded(&mut self, number: u32, answer: Result<String, Refusal>) {
        if self.state != State::Open {
            return;
        }
        let Some(sent) = self.sent.get(&number) else { return };
        match answer {
            Ok(tag) => {
                self.sent.remove(&number);
                self.tags.insert(number, tag);
                self.go_on();
            }
            Err(refusal) if refusal.is_transient() && sent.attempts < ATTEMPTS => self.send_part(number),
            Err(refusal) => self.fail(refusal),
        }
    }

    /// The answer to [`Action::Put`] or to [`Action::Complete`]: the tag of the object.
    pub fn finished(&mut self, answer: Result<String, Refusal>) {
        match answer {
            Ok(tag) if self.state == State::Open && self.step == Step::Ending => {
                self.whole = Arc::default();
                self.state = State::Done(tag);
            }
            Ok(_) => {}
            Err(refusal) => self.retry_step(refusal),
        }
    }

    fn retry_step(&mut self, refusal: Refusal) {
        if self.state != State::Open || !matches!(self.step, Step::Creating | Step::Ending) {
            return;
        }
        if refusal.is_transient() && self.attempts < ATTEMPTS { self.send_step() } else { self.fail(refusal) }
    }

    fn fail(&mut self, reason: Refusal) {
        self.actions.clear();
        if !self.id.is_empty() {
            self.actions.push(Action::Abort { upload: self.id.clone() });
        }
        self.buffer = Vec::new();
        self.whole = Arc::default();
        self.sent.clear();
        self.state = State::Failed(reason);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_stream_grow_and_those_of_a_known_length_do_not() {
        let mut upload = Upload::new(None);
        for (last, length) in [(0, PART), (999, PART), (1_000, 2 * PART), (9_999, 512 * PART)] {
            upload.last = last;
            assert_eq!(upload.next_length(), length);
        }
        let known = Upload { last: 5_000, ..Upload::new(Some(1 << 30)) };
        assert_eq!(known.next_length(), PART);
    }
}
