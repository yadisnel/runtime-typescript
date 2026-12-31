//! A connection to a server and what survives it: the subscriptions, the requests and the messages that wait.

use std::collections::{BTreeMap, VecDeque};

use rt_json_core::{Object, to_string};

use crate::nkey::{UserKey, credentials};
use crate::proto::{Decoder, Error, Info, Message, Operation, is_subject, publish};

/// The most bytes that wait for a connection.
const MOST_WAITING: usize = 8 * 1024 * 1024;
/// How many `PING` without an answer mean that the server is gone.
const MOST_PINGS: usize = 2;
/// The code of the server when nobody hears a request.
const NO_RESPONDERS: u16 = 503;

/// Who the client is for the server.
#[derive(Clone, Copy, Default)]
pub enum Login<'a> {
    /// Nobody.
    #[default]
    None,
    /// A token.
    Token(&'a str),
    /// A user and a password.
    User(&'a str, &'a str),
    /// The seed of the key of a user.
    Key(&'a str),
    /// The text of a `.creds` file.
    Credentials(&'a str),
}

impl Login<'_> {
    /// Adds what the server checks to `options`.
    fn add_to(self, options: &mut Object, nonce: Option<&str>) -> Option<()> {
        let sign = |options: &mut Object, seed: &str| {
            let key = UserKey::from_seed(seed)?;
            options.insert("sig", key.sign(nonce.unwrap_or_default()));
            Some(key)
        };
        match self {
            Login::None => {}
            Login::Token(token) => {
                options.insert("auth_token", token);
            }
            Login::User(user, password) => {
                options.insert("user", user);
                options.insert("pass", password);
            }
            Login::Key(seed) => {
                let key = sign(options, seed)?;
                options.insert("nkey", key.public());
            }
            Login::Credentials(text) => {
                let (jwt, seed) = credentials(text)?;
                sign(options, seed)?;
                options.insert("jwt", jwt);
            }
        }
        Some(())
    }
}

/// What came from the server.
#[derive(Debug, PartialEq, Eq)]
pub enum Event<W> {
    /// The first words of the server. The core starts TLS when it asks for it, and calls [`Client::login`].
    Hello(Info),
    /// The server took the login. The messages that waited are in the output.
    Ready,
    /// The cluster changed, or the server is about to stop.
    Info(Info),
    /// A message for a subscription, and whether it is the last one.
    Message(u64, Message, bool),
    /// The reply to a request, or `None` when nobody hears its subject.
    Reply(W, Option<Message>),
    /// The server has read all that came before the flush.
    Flushed(W),
    /// The server refused an operation and the connection goes on.
    Refused(Refused<W>),
}

/// What an error of the server ends.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused<W> {
    /// The reason of the server.
    pub reason: String,
    /// The subscriptions that it does not permit.
    pub subscriptions: Vec<u64>,
    /// Those that wait for a reply that will not come.
    pub requests: Vec<W>,
}

/// A request that waits for its reply.
#[derive(Debug)]
struct Asked<W> {
    subject: String,
    who: W,
}

#[derive(Debug)]
struct Subscription {
    subject: String,
    queue: Option<String>,
    /// The messages that are missing when there is a limit.
    left: Option<u64>,
    /// Whether the server was told to send no more.
    is_draining: bool,
}

impl Subscription {
    fn write(&self, sid: u64, out: &mut Vec<u8>) {
        let queue = self.queue.as_ref().map(|queue| format!("{queue} ")).unwrap_or_default();
        out.extend(format!("SUB {} {queue}{sid}\r\n", self.subject).bytes());
        if let Some(left) = self.left {
            out.extend(format!("UNSUB {sid} {left}\r\n").bytes());
        }
    }
}

/// Who waits for a `PONG`.
#[derive(Debug)]
enum Ping<W> {
    Login,
    Alive,
    Flush(W),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Without a connection, or before the first words of the server.
    Away,
    /// Before the answer to the login.
    Greeted,
    Ready,
}

/// A client. `W` says who waits for a reply.
#[derive(Debug)]
pub struct Client<W> {
    state: State,
    info: Info,
    output: Vec<u8>,
    /// What was published without a connection.
    waiting: Vec<u8>,
    decoder: Decoder,
    subscriptions: BTreeMap<u64, Subscription>,
    last_sid: u64,
    /// The start of the subjects of the replies.
    inbox: String,
    /// The subscription of the replies, from the first request.
    inbox_sid: Option<u64>,
    requests: BTreeMap<u64, Asked<W>>,
    last_request: u64,
    pings: VecDeque<Ping<W>>,
}

impl<W> Client<W> {
    /// A client without a connection. `id` is a random text of letters and digits that no other client has.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            state: State::Away,
            info: Info { max_payload: MOST_WAITING, ..Info::default() },
            output: Vec::new(),
            waiting: Vec::new(),
            decoder: Decoder::default(),
            subscriptions: BTreeMap::new(),
            last_sid: 0,
            inbox: format!("_INBOX.{id}"),
            inbox_sid: None,
            requests: BTreeMap::new(),
            last_request: 0,
            pings: VecDeque::new(),
        }
    }

    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.decoder.feed(bytes);
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// Notes that the connection is lost. The subscriptions and the requests stay for the next one, and those that wait
    /// for a flush come back: nobody knows whether the server read what came before.
    pub fn disconnected(&mut self) -> Vec<W> {
        self.state = State::Away;
        self.decoder = Decoder::default();
        self.output.clear();
        self.subscriptions.retain(|_, subscription| !subscription.is_draining);
        let flushes =
            self.pings.drain(..).filter_map(|ping| if let Ping::Flush(who) = ping { Some(who) } else { None });
        flushes.collect()
    }

    /// Answers the first words of the server with the login and the subscriptions. `is_tls` says whether the connection
    /// went on over TLS after them.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`] when bytes came between those words and TLS, which anyone on the way can add, and
    /// [`Error::Server`] for a key or a file of credentials that is not one.
    pub fn login(&mut self, login: Login<'_>, name: Option<&str>, is_tls: bool) -> Result<(), Error> {
        if is_tls && !self.decoder.is_empty() {
            return Err(Error::Malformed);
        }
        let mut options = Object::new();
        for (option, value) in [("verbose", false), ("pedantic", false), ("tls_required", is_tls), ("headers", true)] {
            options.insert(option, value);
        }
        options.insert("no_responders", true);
        options.insert("lang", "rt");
        options.insert("version", env!("CARGO_PKG_VERSION"));
        options.insert("protocol", 1_i64);
        if let Some(name) = name {
            options.insert("name", name);
        }
        let added = login.add_to(&mut options, self.info.nonce.as_deref());
        added.ok_or_else(|| Error::Server("the credentials of the client have a wrong form".into()))?;
        let options = to_string(&options.into()).map_err(|_| Error::Malformed)?;
        self.output.extend(format!("CONNECT {options}\r\n").bytes());
        for (sid, subscription) in &self.subscriptions {
            subscription.write(*sid, &mut self.output);
        }
        self.ping(Ping::Login);
        Ok(())
    }

    fn ping(&mut self, who: Ping<W>) {
        self.output.extend(b"PING\r\n");
        self.pings.push_back(who);
    }

    /// Publishes a message. Without a connection it waits for one.
    ///
    /// # Errors
    ///
    /// [`Error::Subject`], [`Error::Header`], [`Error::Payload`], and [`Error::Full`] without a connection.
    pub fn publish(
        &mut self,
        subject: &str,
        reply: Option<&str>,
        headers: &[(&str, &str)],
        payload: &[u8],
    ) -> Result<(), Error> {
        let is_ready = self.state == State::Ready;
        let out = if is_ready { &mut self.output } else { &mut self.waiting };
        let before = out.len();
        publish(subject, reply, headers, payload, self.info.max_payload, out)?;
        if !is_ready && out.len() > MOST_WAITING {
            out.truncate(before);
            return Err(Error::Full);
        }
        Ok(())
    }

    /// Subscribes to a subject, in a group of which one member gets each message when there is a `queue`, and until `most`
    /// messages when there is a limit. Gives the number of the subscription.
    ///
    /// # Errors
    ///
    /// [`Error::Subject`].
    pub fn subscribe(&mut self, subject: &str, queue: Option<&str>, most: Option<u64>) -> Result<u64, Error> {
        if !is_subject(subject, true) || queue.is_some_and(|queue| !is_subject(queue, false)) || most == Some(0) {
            return Err(Error::Subject);
        }
        self.last_sid += 1;
        let subscription = Subscription {
            subject: subject.to_owned(),
            queue: queue.map(str::to_owned),
            left: most,
            is_draining: false,
        };
        if self.state != State::Away {
            subscription.write(self.last_sid, &mut self.output);
        }
        self.subscriptions.insert(self.last_sid, subscription);
        Ok(self.last_sid)
    }

    /// Ends a subscription at once. Its messages on their way are dropped.
    pub fn unsubscribe(&mut self, sid: u64) {
        let known = self.subscriptions.remove(&sid);
        if known.is_some_and(|known| !known.is_draining) && self.state != State::Away {
            self.output.extend(format!("UNSUB {sid}\r\n").bytes());
        }
    }

    /// Sends a request and gives its number, for [`Client::cancel`].
    ///
    /// # Errors
    ///
    /// Those of [`Client::publish`], with `who`.
    pub fn request(
        &mut self,
        subject: &str,
        headers: &[(&str, &str)],
        payload: &[u8],
        who: W,
    ) -> Result<u64, (Error, W)> {
        let number = self.last_request + 1;
        if self.inbox_sid.is_none() {
            match self.subscribe(&format!("{}.*", self.inbox), None, None) {
                Ok(sid) => self.inbox_sid = Some(sid),
                Err(error) => return Err((error, who)),
            }
        }
        let reply = format!("{}.{number}", self.inbox);
        if let Err(error) = self.publish(subject, Some(&reply), headers, payload) {
            return Err((error, who));
        }
        self.last_request = number;
        self.requests.insert(number, Asked { subject: subject.to_owned(), who });
        Ok(number)
    }

    /// Stops waiting for the reply to a request.
    pub fn cancel(&mut self, request: u64) -> Option<W> {
        self.requests.remove(&request).map(|asked| asked.who)
    }

    /// Those that wait for the reply to a request, which will not come.
    pub fn take_requests(&mut self) -> Vec<W> {
        std::mem::take(&mut self.requests).into_values().map(|asked| asked.who).collect()
    }

    /// Asks the server to say when it has read all that came before.
    ///
    /// # Errors
    ///
    /// `who`, without a connection.
    pub fn flush(&mut self, who: W) -> Result<(), W> {
        if self.state != State::Ready {
            return Err(who);
        }
        self.ping(Ping::Flush(who));
        Ok(())
    }

    /// Ends every subscription but that of the replies. The messages on their way still come until the
    /// [`Event::Flushed`] of `who`.
    ///
    /// # Errors
    ///
    /// `who`, without a connection.
    pub fn drain(&mut self, who: W) -> Result<(), W> {
        if self.state != State::Ready {
            return Err(who);
        }
        for (sid, subscription) in &mut self.subscriptions {
            if Some(*sid) != self.inbox_sid && !subscription.is_draining {
                subscription.is_draining = true;
                self.output.extend(format!("UNSUB {sid}\r\n").bytes());
            }
        }
        self.flush(who)
    }

    /// Asks whether the server is there, which the core does from time to time. `false` when it did not answer the last
    /// times: the connection is lost.
    #[must_use]
    pub fn is_alive(&mut self) -> bool {
        if self.state != State::Ready {
            return true;
        }
        if self.pings.iter().filter(|ping| matches!(ping, Ping::Alive)).count() == MOST_PINGS {
            return false;
        }
        self.ping(Ping::Alive);
        true
    }

    /// What came next, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`], [`Error::TooLong`] and [`Error::Server`]. The connection is closed then.
    pub fn next_event(&mut self) -> Result<Option<Event<W>>, Error> {
        while let Some(operation) = self.decoder.next_operation()? {
            if let Some(event) = self.take(operation)? {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    fn take(&mut self, operation: Operation) -> Result<Option<Event<W>>, Error> {
        Ok(match operation {
            Operation::Info(info) => {
                let is_first = self.state == State::Away;
                self.info = info.clone();
                if is_first {
                    self.state = State::Greeted;
                }
                Some(if is_first { Event::Hello(info) } else { Event::Info(info) })
            }
            Operation::Message(sid, message) => self.message(sid, message),
            Operation::Ping => {
                self.output.extend(b"PONG\r\n");
                None
            }
            Operation::Pong => self.pong()?,
            Operation::Ok => None,
            Operation::Error(text) if is_harmless(&text) => Some(Event::Refused(self.refused(text))),
            Operation::Error(text) => return Err(Error::Server(text)),
        })
    }

    /// What an error leaves without a use: `Permissions Violation for Subscription to "a.b" using queue "c"`, or
    /// `Permissions Violation for Publish to "a.b"`.
    fn refused(&mut self, reason: String) -> Refused<W> {
        let kind = reason.to_ascii_lowercase();
        let mut quoted = reason.split('"').skip(1).step_by(2);
        let (subject, queue) = (quoted.next(), quoted.next());
        let mut refused = Refused { reason: String::new(), subscriptions: Vec::new(), requests: Vec::new() };
        if kind.contains("for subscription to") {
            let known = self.subscriptions.extract_if(.., |_, subscription| {
                Some(subscription.subject.as_str()) == subject && subscription.queue.as_deref() == queue
            });
            refused.subscriptions = known.map(|(sid, _)| sid).collect();
        } else if kind.contains("for publish to") {
            let known = self.requests.extract_if(.., |_, asked| Some(asked.subject.as_str()) == subject);
            refused.requests = known.map(|(_, asked)| asked.who).collect();
        }
        if self.inbox_sid.is_some_and(|sid| refused.subscriptions.contains(&sid)) {
            // No reply can come.
            self.inbox_sid = None;
            refused.requests = self.take_requests();
        }
        refused.reason = reason;
        refused
    }

    fn pong(&mut self) -> Result<Option<Event<W>>, Error> {
        Ok(match self.pings.pop_front().ok_or(Error::Malformed)? {
            Ping::Alive => None,
            Ping::Flush(who) => Some(Event::Flushed(who)),
            Ping::Login => {
                self.state = State::Ready;
                self.output.append(&mut self.waiting);
                Some(Event::Ready)
            }
        })
    }

    fn message(&mut self, sid: u64, message: Message) -> Option<Event<W>> {
        if Some(sid) == self.inbox_sid {
            let number = message.subject.strip_prefix(&self.inbox)?.strip_prefix('.')?.parse().ok()?;
            let who = self.requests.remove(&number)?.who;
            let is_heard = message.status.as_ref().is_none_or(|(code, _)| *code != NO_RESPONDERS);
            return Some(Event::Reply(who, is_heard.then_some(message)));
        }
        let left = &mut self.subscriptions.get_mut(&sid)?.left;
        if let Some(left) = left {
            *left -= 1;
        }
        let is_last = *left == Some(0);
        if is_last {
            self.subscriptions.remove(&sid);
        }
        Some(Event::Message(sid, message, is_last))
    }
}

/// Whether the connection goes on after an error of the server.
fn is_harmless(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.starts_with("permissions violation") || text.starts_with("invalid subject")
}
