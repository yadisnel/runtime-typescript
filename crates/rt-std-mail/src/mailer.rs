//! The connections of a mailer in a core: each one carries a message at a time, and waits for the next one.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rt_std_net::link::{Every, Limit, Link, detach, random};
use rt_std_net::wait::Waiters;
use rt_std_net::{ClientOptions, NetError};

use crate::dkim::{self, Signer};
use crate::mime::{self, Built, Message};
use crate::smtp::{self, Event, Login, Outcome, Reply, Security, Session};

/// How long a connection waits for another message. The servers wait for five minutes at least (RFC 5321, section
/// 4.5.3.2.7), and many for less.
const IDLE: Duration = Duration::from_secs(30);

/// How a mailer works.
#[derive(Clone, Debug)]
pub struct Options {
    /// The host of the server.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// How the connections are protected.
    pub security: Security,
    /// The most connections.
    pub pool: usize,
    /// How long a message may take, with its connection.
    pub timeout: Duration,
    /// Who signs the messages.
    pub signer: Option<Signer>,
    /// The options of TLS.
    pub tls: ClientOptions,
}

/// Why a message did not go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The message is wrong.
    Message(mime::Error),
    /// The message has no signature.
    Signature(dkim::Error),
    /// The connection failed.
    Net(NetError),
    /// The server and the client do not understand each other.
    Smtp(smtp::Error),
    /// The server refused the message.
    Refused(Reply),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(error) => error.fmt(f),
            Self::Signature(error) => error.fmt(f),
            Self::Net(error) => error.fmt(f),
            Self::Smtp(error) => error.fmt(f),
            Self::Refused(reply) => write!(f, "the mail server refused the message: {reply}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<NetError> for Error {
    fn from(error: NetError) -> Self {
        Self::Net(error)
    }
}

/// What happened to a message that the server took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The value of `Message-ID`.
    pub id: String,
    /// The addresses that get it.
    pub accepted: Vec<String>,
    /// The addresses that the server refused.
    pub rejected: Vec<String>,
    /// Those of them that the server may take later.
    pub deferred: Vec<String>,
}

impl Sent {
    /// What a message ended with, or the answer that kept it from everybody.
    fn of(id: String, outcome: Outcome) -> Result<Self, Reply> {
        let Outcome { accepted, rejected, refused } = outcome;
        let is_later = |(_, reply): &&(String, Reply)| reply.is_transient();
        let deferred: Vec<String> = rejected.iter().filter(is_later).map(|(address, _)| address.clone()).collect();
        // One that may go later counts more: the message is worth another attempt.
        let nobody = || rejected.iter().find(is_later).or(rejected.first()).map(|(_, reply)| reply.clone());
        if let Some(reply) = refused.or_else(|| if accepted.is_empty() { nobody() } else { None }) {
            return Err(reply);
        }
        Ok(Self { id, accepted, rejected: rejected.into_iter().map(|(address, _)| address).collect(), deferred })
    }
}

/// A connection that takes messages.
struct Connection {
    link: Link,
    session: Session,
    /// Whether the server has said something since the last message started.
    has_answered: bool,
    /// When its last message ended.
    since: Instant,
}

/// A mailer.
pub struct Mailer {
    options: Options,
    idle: RefCell<Vec<Connection>>,
    /// The connections, also those that carry a message.
    open: Cell<usize>,
    changes: Waiters,
    /// Closes the connections that wait.
    closer: Cell<Option<Every>>,
}

impl fmt::Debug for Mailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mailer").field("host", &self.options.host).field("open", &self.open).finish_non_exhaustive()
    }
}

/// What a mailer has for a message.
enum Taken {
    /// A connection that waited.
    Waiting(Box<Connection>),
    /// The room of a new one.
    New,
}

/// The room of a connection among those of a mailer.
struct Room<'a>(Option<&'a Mailer>);

impl Room<'_> {
    /// A connection that waits has the room now.
    fn fill(mut self) {
        self.0 = None;
    }
}

impl Drop for Room<'_> {
    fn drop(&mut self) {
        if let Some(mailer) = self.0 {
            mailer.open.set(mailer.open.get() - 1);
            mailer.changes.wake();
        }
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// The name of this machine, for the servers.
fn own_name() -> String {
    // A session writes `localhost` when there is none.
    std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_owned()
}

/// Builds a message with its own `Message-ID`.
///
/// # Errors
///
/// [`Error::Message`], and [`Error::Net`] when the system has no random bytes.
pub fn build(message: &Message) -> Result<Built, Error> {
    let unique = u128::from_ne_bytes(random()?);
    message.build(now(), &format!("{unique:032x}")).map_err(Error::Message)
}

impl Connection {
    async fn connect(options: &Options, login: Option<Login>) -> Result<Self, Error> {
        // The limit of the message is also the one of its connection.
        let limit = Limit::after(None);
        let mut link = Link::connect(&options.host, options.port, limit, None).await?;
        if options.security == Security::Tls {
            link = link.secure(&options.host, options.tls.clone(), limit).await?;
        }
        let session = Session::new(options.security, &own_name(), login);
        let mut connection = Self { link, session, has_answered: false, since: Instant::now() };
        if connection.next().await? == Event::StartTls {
            let link = connection.link.clone();
            connection.link = link.secure(&options.host, options.tls.clone(), limit).await?;
            connection.session.secured();
            connection.next().await?;
        }
        Ok(connection)
    }

    /// Talks with the server until the session has something to say.
    async fn next(&mut self) -> Result<Event, Error> {
        loop {
            let event = self.session.next_event().map_err(Error::Smtp)?;
            let out = self.session.take_output();
            if !out.is_empty() {
                self.link.write(out).await?;
            }
            if let Some(event) = event {
                return Ok(event);
            }
            let data = self.link.read().await?;
            if data.is_empty() {
                let (code, syscall) = ("ECONNRESET", "read");
                let message = format!("{syscall} {code}: the mail server closed the connection");
                return Err(Error::Net(NetError { code, syscall, message }));
            }
            self.has_answered = true;
            self.session.feed(&data);
        }
    }

    async fn send(&mut self, built: &Built, content: &str) -> Result<Outcome, Error> {
        self.has_answered = false;
        // The addresses of a message that is built are right, and a connection that waits takes a message.
        let wrong = |_| Error::Smtp(smtp::Error::Malformed);
        self.session.send(&built.from, built.recipients.clone(), content.to_owned()).map_err(wrong)?;
        loop {
            if let Event::Done(outcome) = self.next().await? {
                return Ok(outcome);
            }
        }
    }
}

impl Drop for Connection {
    /// Says goodbye when no message is on its way, and closes the connection.
    fn drop(&mut self) {
        self.session.quit();
        let (link, bye) = (self.link.clone(), self.session.take_output());
        detach(async move {
            // A server that left hears no goodbye.
            let _ = link.write(bye).await;
            link.close().await;
        });
    }
}

impl Mailer {
    /// A mailer without connections.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Self {
            options,
            idle: RefCell::default(),
            open: Cell::default(),
            changes: Waiters::default(),
            closer: Cell::default(),
        }
    }

    /// A connection that waits, or room for a new one.
    fn take(&self) -> Option<Taken> {
        if let Some(connection) = self.idle.borrow_mut().pop() {
            return Some(Taken::Waiting(Box::new(connection)));
        }
        (self.open.get() < self.options.pool.max(1)).then(|| {
            self.open.set(self.open.get() + 1);
            Taken::New
        })
    }

    /// Sends a message, in the time of the options.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn send(self: &Rc<Self>, message: &Message, login: Option<Login>) -> Result<Sent, Error> {
        let built = build(message)?;
        let content = match &self.options.signer {
            Some(signer) => signer.sign(&built.text, now()).map_err(Error::Signature)? + &built.text,
            None => built.text.clone(),
        };
        let outcome = self.limited(self.deliver(&built, &content, login)).await?;
        Sent::of(built.id, outcome).map_err(Error::Refused)
    }

    async fn limited<T>(&self, operation: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
        let limit = Limit::after(Some(self.options.timeout));
        limit.on("send", async { Ok(operation.await) }).await?
    }

    async fn deliver(self: &Rc<Self>, built: &Built, content: &str, login: Option<Login>) -> Result<Outcome, Error> {
        loop {
            let taken = self.changes.until(|| self.take()).await;
            let room = Room(Some(self));
            let (mut connection, had_waited) = match taken {
                Taken::Waiting(connection) => (*connection, true),
                // The state of a handshake is large.
                Taken::New => (Box::pin(Connection::connect(&self.options, login.clone())).await?, false),
            };
            // What came while no message was on its way is the answer to none, such as a goodbye.
            if had_waited && connection.link.has_unasked().await {
                continue;
            }
            match connection.send(built, content).await {
                Ok(outcome) => {
                    // In a core this also begins the read that sees what comes while the connection waits.
                    if !connection.link.has_unasked().await {
                        self.keep(connection, room);
                    }
                    return Ok(outcome);
                }
                // The server closes the connection, which was there for long or carried many, and took nothing.
                Err(Error::Smtp(smtp::Error::Refused(_))) if had_waited => {}
                // The server had closed the connection, so the message did not go.
                Err(Error::Net(_)) if had_waited && !connection.has_answered => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// Leaves a connection with its room for the next message.
    fn keep(self: &Rc<Self>, mut connection: Connection, room: Room<'_>) {
        connection.since = Instant::now();
        self.idle.borrow_mut().push(connection);
        room.fill();
        self.changes.wake();
        let closer = self.closer.take().unwrap_or_else(|| {
            let mailer = Rc::downgrade(self);
            Every::new(IDLE, move || mailer.upgrade().is_some_and(|mailer| mailer.close_old()))
        });
        self.closer.set(Some(closer));
    }

    /// Closes the connections that have waited for long, and says whether others wait.
    fn close_old(&self) -> bool {
        let is_old = |connection: &mut Connection| connection.since.elapsed() >= IDLE;
        let old: Vec<Connection> = self.idle.borrow_mut().extract_if(.., is_old).collect();
        self.open.set(self.open.get() - old.len());
        let others_wait = !self.idle.borrow().is_empty();
        if !others_wait {
            self.closer.take();
        }
        others_wait
    }

    /// Connects and logs in.
    ///
    /// # Errors
    ///
    /// Any of [`Error`] but those of a message.
    pub async fn verify(&self, login: Option<Login>) -> Result<(), Error> {
        self.limited(Box::pin(Connection::connect(&self.options, login))).await.map(drop)
    }

    /// Closes the connections that carry no message.
    pub fn close(&self) {
        let closed = self.idle.take();
        self.open.set(self.open.get() - closed.len());
        self.changes.wake();
    }
}
