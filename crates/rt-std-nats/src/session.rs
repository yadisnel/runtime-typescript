//! The connection of a core to a cluster, and the next one when it is lost.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use rt_std_net::link::{Every, Limit, Link, detach, has_core, random, sleep};
use rt_std_net::wait::{Slot, Waiters};
use rt_std_net::{ClientOptions, NetError};

use crate::client::{Client, Event, Login, Refused};
use crate::error::Error;
use crate::proto::{self, Message};
use crate::servers::{Server, Servers};

/// How long a connection may take, with its login.
const CONNECT: Duration = Duration::from_secs(10);
/// How often the client asks whether the server is there.
const ALIVE: Duration = Duration::from_secs(120);
/// The bytes of messages that a subscriber may leave without reading, and those that may wait for a slow server.
const MOST_BYTES: usize = 64 * 1024 * 1024;

/// Who the client is.
#[derive(Clone, Default)]
pub enum Identity {
    /// Nobody.
    #[default]
    None,
    /// A token.
    Token(String),
    /// A user and a password.
    User(String, String),
    /// The seed of the key of a user.
    Key(String),
    /// The text of a `.creds` file.
    Credentials(String),
}

impl Identity {
    fn login(&self) -> Login<'_> {
        match self {
            Self::None => Login::None,
            Self::Token(token) => Login::Token(token),
            Self::User(user, password) => Login::User(user, password),
            Self::Key(seed) => Login::Key(seed),
            Self::Credentials(text) => Login::Credentials(text),
        }
    }
}

/// How a client works.
#[derive(Clone)]
pub struct Options {
    /// The servers.
    pub servers: Vec<Server>,
    /// The name that the server shows.
    pub name: Option<String>,
    /// Who the client is.
    pub identity: Identity,
    /// The options of TLS.
    pub tls: ClientOptions,
    /// Whether every connection uses TLS, also when the server does not ask for it.
    pub needs_tls: bool,
    /// Whether another connection follows one that is lost.
    pub reconnects: bool,
}

/// What a request or a flush waits for: a reply, or nothing when nobody hears it.
type Answer = Result<Option<Message>, Error>;

/// The messages of a subscription that the program has not read.
#[derive(Default)]
struct Inbox {
    messages: VecDeque<Message>,
    bytes: usize,
    is_over: bool,
    error: Option<Error>,
    /// Whether it may have any number of bytes: whoever asked for these messages said how many.
    is_asked: bool,
    /// Who waits for the next message. Each subscription has its own, so that a message wakes only those that hear it.
    changes: Rc<Waiters>,
}

impl Inbox {
    fn end(&mut self, error: Option<Error>) {
        self.is_over = true;
        self.error = error;
        self.changes.wake();
    }
}

/// A client with its connection.
pub struct Session {
    options: Options,
    client: RefCell<Client<Rc<Slot<Answer>>>>,
    servers: RefCell<Servers>,
    link: RefCell<Option<Link>>,
    inboxes: RefCell<BTreeMap<u64, Inbox>>,
    /// Who waits until the program has read all.
    reads: Waiters,
    /// Why the server refused a message, until a flush says it.
    refused: RefCell<Option<String>>,
    ended: RefCell<Option<Error>>,
    has_output: Cell<bool>,
    /// The bytes that the server has not taken.
    writing: Cell<usize>,
    alive: Cell<Option<Every>>,
}

fn is_closed_by_server() -> Error {
    let (code, syscall) = ("ECONNRESET", "read");
    let message = format!("{syscall} {code}: the server closed the connection");
    Error::Net(NetError { code, syscall, message })
}

fn noise() -> Result<u64, NetError> {
    random().map(u64::from_ne_bytes)
}

/// A name that nothing else has.
pub(crate) fn unique() -> Result<String, Error> {
    Ok(format!("{:032x}", u128::from_ne_bytes(random()?)))
}

impl Session {
    /// Connects to the first server that answers. Each one is tried once.
    ///
    /// # Errors
    ///
    /// The [`Error`] of the last server.
    pub async fn connect(options: Options) -> Result<Rc<Self>, Error> {
        let count = options.servers.len();
        let session = Rc::new(Self {
            client: RefCell::new(Client::new(&unique()?)),
            servers: RefCell::new(Servers::new(options.servers.clone(), noise()?)),
            options,
            link: RefCell::default(),
            inboxes: RefCell::default(),
            reads: Waiters::default(),
            refused: RefCell::default(),
            ended: RefCell::default(),
            has_output: Cell::default(),
            writing: Cell::default(),
            alive: Cell::default(),
        });
        let mut last = Error::Config("there is no server to connect to".to_owned());
        for _ in 0..count {
            match session.attempt().await {
                Ok(()) => {
                    session.start();
                    return Ok(session);
                }
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    /// Reads the connection, and asks from time to time whether the server is there.
    fn start(self: &Rc<Self>) {
        if !has_core() {
            return;
        }
        detach(Rc::clone(self).run());
        let session = Rc::downgrade(self);
        self.alive.set(Some(Every::new(ALIVE, move || {
            let Some(session) = session.upgrade().filter(|session| session.is_open()) else { return false };
            if session.client.borrow_mut().is_alive() {
                session.write_later();
            } else {
                session.hang_up();
            }
            true
        })));
    }

    /// Closes the connection, whose reader goes on with another one.
    fn hang_up(&self) {
        if let Some(link) = self.link.borrow().clone() {
            detach(async move { link.close().await });
        }
    }

    async fn run(self: Rc<Self>) {
        while self.is_open() {
            self.step().await;
        }
    }

    /// Reads once, or connects again when the connection is lost.
    async fn step(self: &Rc<Self>) {
        let link = self.link.borrow().clone();
        let read = match link {
            Some(link) => link.read().await.map_err(Error::from),
            None => Err(Error::Closed),
        };
        let ended = match read {
            Ok(data) if data.is_empty() => Err(is_closed_by_server()),
            Ok(data) => {
                self.client.borrow_mut().feed(&data);
                self.take_events()
            }
            Err(error) => Err(error),
        };
        self.write_later();
        if let Err(error) = ended
            && self.is_open()
        {
            self.lost();
            if self.options.reconnects {
                self.reconnect().await;
            } else {
                self.end(&error);
            }
        }
    }

    /// Ends what cannot go on in another connection.
    fn lost(&self) {
        let link = self.link.take();
        for flush in self.client.borrow_mut().disconnected() {
            flush.settle(Err(is_closed_by_server()));
        }
        if let Some(link) = link {
            detach(async move { link.close().await });
        }
    }

    async fn reconnect(self: &Rc<Self>) {
        while self.is_open() && self.attempt().await.is_err() {}
        self.write_later();
    }

    /// Waits for the turn of the next server, and connects to it.
    async fn attempt(&self) -> Result<(), Error> {
        let next = self.servers.borrow_mut().next_server(noise()?).map(|(server, wait)| (server.clone(), wait));
        let Some((server, wait)) = next else { return Err(Error::Closed) };
        if wait > 0 {
            sleep(Duration::from_millis(wait)).await;
        }
        if !self.is_open() {
            return Err(Error::Closed);
        }
        let limit = Limit::after(Some(CONNECT));
        let link = Link::connect(&server.host, server.port, limit, None).await?;
        let under = link.clone();
        let greeted = limit.on("connect", async { Ok(self.greet(link, &server, limit).await) }).await;
        match greeted.map_err(Error::from).and_then(|greeted| greeted) {
            Ok(link) if self.is_open() => {
                self.link.replace(Some(link));
                self.servers.borrow_mut().connected();
                Ok(())
            }
            ended => {
                self.client.borrow_mut().disconnected();
                under.close().await;
                Err(ended.err().unwrap_or(Error::Closed))
            }
        }
    }

    /// Talks with a server until it takes the login.
    async fn greet(&self, mut link: Link, server: &Server, limit: Limit) -> Result<Link, Error> {
        loop {
            let data = link.read().await?;
            if data.is_empty() {
                return Err(is_closed_by_server());
            }
            self.client.borrow_mut().feed(&data);
            loop {
                let event = self.client.borrow_mut().next_event()?;
                match event {
                    None => break,
                    Some(Event::Hello(info)) => {
                        let is_tls = info.tls_required || server.is_tls || self.options.needs_tls;
                        self.servers.borrow_mut().told(&info.servers);
                        if is_tls {
                            link = Box::pin(link.secure(&server.host, self.options.tls.clone(), limit)).await?;
                        }
                        let Options { identity, name, .. } = &self.options;
                        self.client.borrow_mut().login(identity.login(), name.as_deref(), is_tls)?;
                    }
                    Some(Event::Ready) => {
                        let output = self.client.borrow_mut().take_output();
                        link.write(output).await?;
                        // What came after the login.
                        self.take_events()?;
                        return Ok(link);
                    }
                    Some(event) => self.take(event),
                }
            }
            let output = self.client.borrow_mut().take_output();
            if !output.is_empty() {
                link.write(output).await?;
            }
        }
    }

    fn take_events(&self) -> Result<(), Error> {
        loop {
            let event = self.client.borrow_mut().next_event()?;
            match event {
                Some(event) => self.take(event),
                None => return Ok(()),
            }
        }
    }

    fn take(&self, event: Event<Rc<Slot<Answer>>>) {
        match event {
            Event::Message(sid, message, is_last) => self.deliver(sid, message, is_last),
            Event::Reply(who, message) => who.settle(Ok(message)),
            Event::Flushed(who) => who.settle(Ok(None)),
            Event::Info(info) => {
                self.servers.borrow_mut().told(&info.servers);
                if info.is_leaving {
                    self.hang_up();
                }
            }
            Event::Refused(refused) => self.refuse(refused),
            // The login was before.
            Event::Hello(_) | Event::Ready => {}
        }
    }

    /// Tells who waits for something that the server does not permit. A message has nobody, so the next flush says it.
    fn refuse(&self, Refused { reason, subscriptions, requests }: Refused<Rc<Slot<Answer>>>) {
        if subscriptions.is_empty() && requests.is_empty() {
            self.refused.replace(Some(reason));
            return;
        }
        for sid in subscriptions {
            if let Some(inbox) = self.inboxes.borrow_mut().get_mut(&sid) {
                inbox.end(Some(Error::Refused(reason.clone())));
            }
        }
        for who in requests {
            who.settle(Err(Error::Refused(reason.clone())));
        }
    }

    fn deliver(&self, sid: u64, message: Message, is_last: bool) {
        let mut is_slow = false;
        if let Some(inbox) = self.inboxes.borrow_mut().get_mut(&sid).filter(|inbox| !inbox.is_over) {
            inbox.bytes += message.payload.len();
            inbox.messages.push_back(message);
            is_slow = inbox.bytes > MOST_BYTES && !inbox.is_asked;
            if is_last || is_slow {
                inbox.end(is_slow.then_some(Error::Slow));
            } else {
                inbox.changes.wake();
            }
        }
        if is_slow {
            self.client.borrow_mut().unsubscribe(sid);
        }
    }

    /// Whether the program has not closed it and it has a connection or waits for one.
    pub fn is_open(&self) -> bool {
        self.ended.borrow().is_none()
    }

    fn checked(&self) -> Result<(), Error> {
        self.ended.borrow().clone().map_or(Ok(()), Err)
    }

    /// Writes at the end of the tick, once for all that the program sent in it.
    fn write_later(self: &Rc<Self>) {
        if self.is_open() && self.link.borrow().is_some() && !self.has_output.replace(true) {
            detach(Rc::clone(self).write());
        }
    }

    async fn write(self: Rc<Self>) {
        self.has_output.set(false);
        let Some(link) = self.link.borrow().clone() else { return };
        let output = self.client.borrow_mut().take_output();
        if output.is_empty() {
            return;
        }
        let count = output.len();
        self.writing.set(self.writing.get() + count);
        let written = link.write(output).await;
        self.writing.set(self.writing.get() - count);
        if written.is_err() {
            // The reader sees the end of the connection, and goes on with another one.
            link.close().await;
        }
    }

    /// Reads until `is_done` where no task of a core does it.
    async fn pump(self: &Rc<Self>, is_done: impl Fn() -> bool) {
        while !has_core() && self.is_open() && !is_done() {
            Box::pin(self.step()).await;
        }
    }

    async fn answer(self: &Rc<Self>, slot: &Rc<Slot<Answer>>) -> Answer {
        self.write_later();
        self.pump(|| slot.is_settled()).await;
        if slot.is_settled() || self.is_open() { slot.wait().await } else { Err(Error::Closed) }
    }

    /// Publishes a message.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn publish(
        self: &Rc<Self>,
        subject: &str,
        reply: Option<&str>,
        headers: &[(&str, &str)],
        payload: &[u8],
    ) -> Result<(), Error> {
        self.checked()?;
        if self.writing.get() > MOST_BYTES {
            return Err(proto::Error::Full.into());
        }
        self.client.borrow_mut().publish(subject, reply, headers, payload)?;
        self.write_later();
        Ok(())
    }

    /// Subscribes to a subject and gives the number of the subscription.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn subscribe(self: &Rc<Self>, subject: &str, queue: Option<&str>, most: Option<u64>) -> Result<u64, Error> {
        self.hear(subject, queue, most, Inbox::default())
    }

    /// Subscribes to a subject for messages that the program asks for by their number, whatever their bytes are.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn subscribe_to_asked(self: &Rc<Self>, subject: &str) -> Result<u64, Error> {
        self.hear(subject, None, None, Inbox { is_asked: true, ..Inbox::default() })
    }

    fn hear(
        self: &Rc<Self>,
        subject: &str,
        queue: Option<&str>,
        most: Option<u64>,
        inbox: Inbox,
    ) -> Result<u64, Error> {
        self.checked()?;
        let sid = self.client.borrow_mut().subscribe(subject, queue, most)?;
        self.inboxes.borrow_mut().insert(sid, inbox);
        self.write_later();
        Ok(sid)
    }

    /// Ends a subscription.
    pub fn unsubscribe(self: &Rc<Self>, sid: u64) {
        if let Some(mut inbox) = self.inboxes.borrow_mut().remove(&sid) {
            inbox.end(None);
        }
        self.client.borrow_mut().unsubscribe(sid);
        self.reads.wake();
        self.write_later();
    }

    /// The next message of a subscription, or nothing when it has ended.
    ///
    /// # Errors
    ///
    /// The [`Error`] that ended the client or the subscription, after the messages that came before.
    pub async fn next(self: &Rc<Self>, sid: u64) -> Result<Option<Message>, Error> {
        self.pump(|| self.inboxes.borrow().get(&sid).is_none_or(|inbox| inbox.is_over || !inbox.messages.is_empty()))
            .await;
        let known = self.inboxes.borrow().get(&sid).map(|inbox| Rc::clone(&inbox.changes));
        let Some(changes) = known else { return Ok(None) };
        changes.until(|| self.next_now(sid)).await
    }

    fn next_now(&self, sid: u64) -> Option<Result<Option<Message>, Error>> {
        let mut inboxes = self.inboxes.borrow_mut();
        let Some(inbox) = inboxes.get_mut(&sid) else { return Some(Ok(None)) };
        if let Some(message) = inbox.messages.pop_front() {
            inbox.bytes -= message.payload.len();
            if inbox.is_over {
                // The end of the client may wait for this.
                self.reads.wake();
            }
            return Some(Ok(Some(message)));
        }
        if inbox.is_over {
            return Some(inbox.error.clone().map_or(Ok(None), Err));
        }
        self.ended.borrow().clone().map(|error| if error == Error::Closed { Ok(None) } else { Err(error) })
    }

    /// Sends a request and gives its reply.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]: `ETIMEDOUT` when no reply comes in time, and [`Error::NoResponders`] when nobody hears it.
    pub async fn request(
        self: &Rc<Self>,
        subject: &str,
        headers: &[(&str, &str)],
        payload: &[u8],
        wait: Duration,
    ) -> Result<Message, Error> {
        self.checked()?;
        let slot = Rc::new(Slot::default());
        let number = self.client.borrow_mut().request(subject, headers, payload, Rc::clone(&slot));
        let number = number.map_err(|(error, _)| Error::from(error))?;
        // A request that nobody waits for any more leaves nothing behind.
        let _request = Request { session: self, number };
        let answer = Limit::after(Some(wait)).on("request", async { Ok(self.answer(&slot).await) }).await?;
        answer?.ok_or(Error::NoResponders)
    }

    /// Waits until the server has read all that was sent before.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]. Without a connection it is `ECONNRESET`, and [`Error::Refused`] when the server refused a message
    /// since the last time.
    pub async fn flush(self: &Rc<Self>) -> Result<(), Error> {
        self.checked()?;
        let slot = Rc::new(Slot::default());
        let asked = self.client.borrow_mut().flush(Rc::clone(&slot));
        asked.map_err(|_| is_closed_by_server())?;
        self.answer(&slot).await?;
        self.refused.take().map_or(Ok(()), |reason| Err(Error::Refused(reason)))
    }

    /// Ends the subscriptions after the messages on their way, and closes the client when the program has read them.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn drain(self: &Rc<Self>) -> Result<(), Error> {
        self.checked()?;
        let slot = Rc::new(Slot::default());
        let asked = self.client.borrow_mut().drain(Rc::clone(&slot));
        asked.map_err(|_| is_closed_by_server())?;
        self.answer(&slot).await?;
        for inbox in self.inboxes.borrow_mut().values_mut() {
            // One that has ended keeps its error.
            let error = inbox.error.take();
            inbox.end(error);
        }
        // What the program publishes for those messages goes before the end.
        if has_core() {
            let is_read = || self.inboxes.borrow().values().all(|inbox| inbox.messages.is_empty()).then_some(());
            self.reads.until(is_read).await;
        }
        let slot = Rc::new(Slot::default());
        let asked = self.client.borrow_mut().flush(Rc::clone(&slot));
        if asked.is_ok() {
            self.answer(&slot).await?;
        }
        self.close();
        Ok(())
    }

    /// Closes the client. The requests without a reply fail, and the subscriptions end.
    pub fn close(&self) {
        self.end(&Error::Closed);
    }

    fn end(&self, error: &Error) {
        if !self.is_open() {
            return;
        }
        self.ended.replace(Some(error.clone()));
        self.alive.take();
        self.lost();
        for who in self.client.borrow_mut().take_requests() {
            who.settle(Err(error.clone()));
        }
        for inbox in self.inboxes.borrow().values() {
            inbox.changes.wake();
        }
        self.reads.wake();
    }
}

/// A request that waits for its reply.
struct Request<'a> {
    session: &'a Session,
    number: u64,
}

impl Drop for Request<'_> {
    fn drop(&mut self) {
        drop(self.session.client.borrow_mut().cancel(self.number));
    }
}
