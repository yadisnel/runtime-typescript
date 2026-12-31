//! The commands of a connection in their order, and who waits for each reply.
//!
//! The commands of a tick of a core are added one after another and go out in one write.

use std::collections::VecDeque;

use crate::resp3::{Decoder, Error, Value, encode};

/// Who waits for a command.
#[derive(Debug)]
struct Waiting<R> {
    reply: R,
    /// The messages that confirm a subscription, and how many are missing. Any other command has a reply of its own.
    confirms: Option<(&'static [u8], usize)>,
}

/// What came from the server.
#[derive(Debug, PartialEq)]
pub enum Event<R> {
    /// The reply of a command. The reply of a subscription is [`Value::Null`] when every channel is confirmed.
    Reply(R, Value),
    /// A message that no command asked for.
    Push(Vec<Value>),
}

/// The commands that a lost connection leaves without a reply.
#[derive(Debug, PartialEq, Eq)]
pub struct Lost<R> {
    /// Those that the server may have run.
    pub sent: Vec<R>,
    /// Those that did not leave, which another connection can run.
    pub unsent: Vec<R>,
}

/// How a subscription changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subscription {
    /// To channels.
    Subscribe,
    /// To the channels that fit patterns.
    PatternSubscribe,
    /// No more to channels.
    Unsubscribe,
    /// No more to patterns.
    PatternUnsubscribe,
}

impl Subscription {
    fn name(self) -> &'static [u8] {
        match self {
            Subscription::Subscribe => b"subscribe",
            Subscription::PatternSubscribe => b"psubscribe",
            Subscription::Unsubscribe => b"unsubscribe",
            Subscription::PatternUnsubscribe => b"punsubscribe",
        }
    }
}

/// The commands and the replies of a connection. `R` says who waits for a reply.
#[derive(Debug)]
pub struct Pipeline<R> {
    output: Vec<u8>,
    waiting: VecDeque<Waiting<R>>,
    /// How many of those that wait are in `output`.
    unsent: usize,
    decoder: Decoder,
}

impl<R> Default for Pipeline<R> {
    fn default() -> Self {
        Self::new(Decoder::default())
    }
}

impl<R> Pipeline<R> {
    /// The pipeline of a new connection.
    #[must_use]
    pub fn new(decoder: Decoder) -> Self {
        Self { output: Vec::new(), waiting: VecDeque::new(), unsent: 0, decoder }
    }

    /// Adds a command. The first one after [`Pipeline::take_output`] gives `true`: the core writes at the end of its
    /// tick, with the commands that come until then.
    pub fn add(&mut self, args: &[&[u8]], reply: R) -> bool {
        self.push(args, Waiting { reply, confirms: None })
    }

    /// Adds a change of the subscriptions to `channels`, as [`Pipeline::add`]. Without channels there is no command, and
    /// `reply` comes back.
    ///
    /// # Errors
    ///
    /// `reply`, when there are no channels.
    pub fn subscribe(&mut self, how: Subscription, channels: &[&[u8]], reply: R) -> Result<bool, R> {
        if channels.is_empty() {
            return Err(reply);
        }
        let args = [&[how.name()], channels].concat();
        Ok(self.push(&args, Waiting { reply, confirms: Some((how.name(), channels.len())) }))
    }

    fn push(&mut self, args: &[&[u8]], waiting: Waiting<R>) -> bool {
        let is_first = self.output.is_empty();
        encode(args, &mut self.output);
        self.waiting.push_back(waiting);
        self.unsent += 1;
        is_first
    }

    /// The bytes to write, which count as sent from here.
    pub fn take_output(&mut self) -> Vec<u8> {
        self.unsent = 0;
        std::mem::take(&mut self.output)
    }

    /// How many commands wait for their reply.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.decoder.feed(bytes);
    }

    /// What came next, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]. The connection is closed then.
    pub fn next_event(&mut self) -> Result<Option<Event<R>>, Error> {
        while let Some(value) = self.decoder.next_value()? {
            let Value::Push(items) = value else {
                // A command that did not leave has no reply yet.
                if self.waiting.len() == self.unsent {
                    return Err(Error::Unasked);
                }
                return Ok(self.waiting.pop_front().map(|waiting| Event::Reply(waiting.reply, value)));
            };
            match self.confirm(&items) {
                None => return Ok(Some(Event::Push(items))),
                Some(0) => return Ok(self.waiting.pop_front().map(|waiting| Event::Reply(waiting.reply, Value::Null))),
                Some(_) => {}
            }
        }
        Ok(None)
    }

    /// Counts a confirmation of the first command that waits, and gives how many are missing.
    fn confirm(&mut self, items: &[Value]) -> Option<usize> {
        let kind = items.first()?.as_bytes()?;
        let is_sent = self.waiting.len() > self.unsent;
        let (name, missing) = self.waiting.front_mut().filter(|_| is_sent)?.confirms.as_mut()?;
        if *name != kind {
            return None;
        }
        *missing -= 1;
        Some(*missing)
    }

    /// The commands without a reply when the connection is lost.
    #[must_use]
    pub fn lost(self) -> Lost<R> {
        let sent = self.waiting.len() - self.unsent;
        let mut waiting = self.waiting.into_iter().map(|waiting| waiting.reply);
        Lost { sent: waiting.by_ref().take(sent).collect(), unsent: waiting.collect() }
    }
}

/// Who the client is for the server.
#[derive(Clone, Copy, Default)]
pub struct Login<'a> {
    /// The user of the access list. That of a password alone is `default`.
    pub username: Option<&'a str>,
    /// The password.
    pub password: Option<&'a str>,
    /// The number of the database.
    pub database: u32,
}

impl Login<'_> {
    /// Adds the first commands of a connection: `HELLO 3` with the password, and `SELECT` for a database that is not 0.
    /// `reply` makes who waits for each one.
    pub fn add_to<R>(self, pipeline: &mut Pipeline<R>, mut reply: impl FnMut() -> R) {
        let mut hello: Vec<&[u8]> = vec![b"HELLO", b"3"];
        // A user without a password is one that has none in the server, and not the one that the server gives to anyone.
        if self.password.is_some() || self.username.is_some() {
            let (user, password) = (self.username.unwrap_or("default"), self.password.unwrap_or_default());
            hello.extend([b"AUTH", user.as_bytes(), password.as_bytes()]);
        }
        pipeline.add(&hello, reply());
        if self.database != 0 {
            pipeline.add(&[b"SELECT", self.database.to_string().as_bytes()], reply());
        }
    }
}
