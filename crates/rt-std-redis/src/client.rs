//! The client of a core: its connections to each server, and where each command goes.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::future::poll_fn;
use std::path::PathBuf;
use std::rc::Rc;
use std::task::Poll;
use std::time::{Duration, Instant};

use rt_hash::sha1;
use rt_std_net::ClientOptions;
use rt_std_net::link::{Limit, Link, pause};
use rt_std_net::wait::Gate;

use crate::cluster::{MOST_ATTEMPTS, Node, Slots, Step, first_key, slot, step, wait};
use crate::connection::{Command, Connection, Outcome, Pending, Pushes};
use crate::error::Error;
use crate::pipeline::{Login, Subscription};
use crate::resp3::{ServerError, Value};
use crate::sentinel;
use crate::subscriptions::{Message, Subscriptions, Topic};

/// How long a connection may take, with its login.
const CONNECT: Duration = Duration::from_secs(10);
/// How long a command that did not leave looks for the server that takes the place of one that does not answer.
const SEARCH: Duration = Duration::from_secs(10);
/// The most connections without a command that wait for one that needs its own.
const MOST_ALONE: usize = 8;

/// Where a server listens.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// A port of a machine.
    Tcp(Node),
    /// A socket of this machine.
    Unix(PathBuf),
}

/// Which servers the client uses.
#[derive(Clone, Debug)]
pub enum Servers {
    /// This one.
    One(Place),
    /// The nodes of the cluster that this one is in.
    Cluster(Node),
    /// The master with this name, which these Sentinels know.
    Sentinel(String, Vec<Node>),
}

/// How a client works.
#[derive(Clone, Debug)]
pub struct Options {
    /// The servers.
    pub servers: Servers,
    /// The options of TLS, when the connections use it.
    pub tls: Option<ClientOptions>,
    /// The user of the access list.
    pub username: Option<String>,
    /// The password.
    pub password: Option<String>,
    /// The number of the database.
    pub database: u32,
    /// The most connections to each server that commands share.
    pub pool: usize,
}

/// The place of a shared connection.
#[derive(Default)]
struct Seat {
    connection: RefCell<Option<Rc<Connection>>>,
    gate: Gate,
    is_connecting: Cell<bool>,
}

impl Seat {
    fn open(&self) -> Option<Rc<Connection>> {
        self.connection.borrow().as_ref().filter(|connection| connection.is_open()).cloned()
    }

    /// How good this seat is for a command: one that writes at the end of this tick is the best, then the one where the
    /// fewest commands wait.
    fn load(&self) -> usize {
        match self.open() {
            _ if self.is_connecting.get() => 0,
            Some(connection) if connection.has_output() => 0,
            Some(connection) => connection.waiting() + 1,
            None => 1,
        }
    }
}

/// Says that a seat has no connection yet, until it is dropped.
struct Connecting<'a>(&'a Cell<bool>);

impl Drop for Connecting<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// A connection that one command or one part of the program has. It goes back when it is free.
pub struct Alone {
    connection: Rc<Connection>,
    place: Place,
}

/// A client.
pub struct Client {
    options: Options,
    seats: RefCell<HashMap<Place, Rc<[Seat]>>>,
    alone: RefCell<Vec<Alone>>,
    /// The master that the Sentinels gave.
    master: RefCell<Option<Node>>,
    /// The slots of the cluster.
    slots: RefCell<Option<Slots>>,
    finds: Gate,
    subscriptions: Rc<Subscriptions>,
    hears: Seat,
    is_closed: Cell<bool>,
}

/// Whether the command waits in the server, and would stop the others of its connection.
fn blocks(command: &Command) -> bool {
    let name = command.first().map(|name| name.to_ascii_uppercase()).unwrap_or_default();
    match name.as_slice() {
        b"BLPOP" | b"BRPOP" | b"BLMOVE" | b"BRPOPLPUSH" | b"BLMPOP" | b"BZPOPMIN" | b"BZPOPMAX" | b"BZMPOP"
        | b"WAIT" | b"WAITAOF" => true,
        b"XREAD" | b"XREADGROUP" => {
            let options = command.iter().take_while(|arg| !arg.eq_ignore_ascii_case(b"STREAMS"));
            options.into_iter().any(|arg| arg.eq_ignore_ascii_case(b"BLOCK"))
        }
        _ => false,
    }
}

/// The name of a command that changes its connection, which the others use.
fn changes_connection(command: &Command) -> Option<String> {
    let name = String::from_utf8_lossy(command.first()?).to_ascii_uppercase();
    let changes = [
        "ASKING",
        "AUTH",
        "DISCARD",
        "EXEC",
        "HELLO",
        "MONITOR",
        "MULTI",
        "PSUBSCRIBE",
        "PSYNC",
        "PUNSUBSCRIBE",
        "QUIT",
        "READONLY",
        "READWRITE",
        "RESET",
        "SELECT",
        "SSUBSCRIBE",
        "SUBSCRIBE",
        "SUNSUBSCRIBE",
        "SYNC",
        "UNSUBSCRIBE",
        "UNWATCH",
        "WATCH",
    ];
    changes.contains(&name.as_str()).then_some(name)
}

impl Alone {
    /// Runs commands one after another, with no other command between them.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn run(&self, commands: &[Command]) -> Result<Vec<Value>, Error> {
        let mut replies = Vec::with_capacity(commands.len());
        for pending in self.connection.send(commands) {
            match pending.outcome().await {
                Outcome::Reply(value) => replies.push(value),
                Outcome::Unsent => return Err(Error::Closed),
                Outcome::Failed(error) => return Err(error),
            }
        }
        Ok(replies)
    }

    /// Closes the connection.
    pub fn close(&self) {
        self.connection.end(&Error::Closed);
    }
}

impl Client {
    /// A client without connections.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Self {
            options,
            seats: RefCell::default(),
            alone: RefCell::default(),
            master: RefCell::default(),
            slots: RefCell::default(),
            finds: Gate::default(),
            subscriptions: Rc::default(),
            hears: Seat::default(),
            is_closed: Cell::default(),
        }
    }

    /// What the options say of who connects.
    fn login(&self) -> Login<'_> {
        Login {
            username: self.options.username.as_deref(),
            password: self.options.password.as_deref(),
            database: self.options.database,
        }
    }

    async fn connect(&self, place: &Place, pushes: Option<Rc<dyn Pushes>>) -> Result<Rc<Connection>, Error> {
        let limit = Limit::after(Some(CONNECT));
        let link = match place {
            Place::Tcp(Node { host, port }) => {
                let link = Link::connect(host, *port, limit, None).await?;
                match &self.options.tls {
                    Some(tls) => Box::pin(link.secure(host, tls.clone(), limit)).await?,
                    None => link,
                }
            }
            Place::Unix(path) => Link::connect_unix(path, limit).await?,
        };
        let login = self.login();
        let connection = limit.on("connect", async { Ok(Connection::open(link, login, pushes).await) }).await??;
        if self.is_closed.get() {
            connection.end(&Error::Closed);
            return Err(Error::Closed);
        }
        Ok(connection)
    }

    /// The connection of a seat, which connects when it has none.
    async fn sit(&self, seat: &Seat, place: &Place, pushes: Option<Rc<dyn Pushes>>) -> Result<Rc<Connection>, Error> {
        if let Some(connection) = seat.open() {
            return Ok(connection);
        }
        let _pass = seat.gate.enter().await;
        if let Some(connection) = seat.open() {
            return Ok(connection);
        }
        seat.is_connecting.set(true);
        let _connecting = Connecting(&seat.is_connecting);
        let connection = self.connect(place, pushes).await?;
        seat.connection.replace(Some(Rc::clone(&connection)));
        Ok(connection)
    }

    /// A connection that commands share.
    async fn shared(&self, place: &Place) -> Result<Rc<Connection>, Error> {
        let seats = Rc::clone(
            self.seats
                .borrow_mut()
                .entry(place.clone())
                .or_insert_with(|| (0..self.options.pool.max(1)).map(|_| Seat::default()).collect()),
        );
        let Some(seat) = seats.iter().min_by_key(|seat| seat.load()) else { return Err(Error::Closed) };
        self.sit(seat, place, None).await
    }

    /// A connection for one command or one part of the program.
    async fn own(&self, place: &Place) -> Result<Alone, Error> {
        let waits = {
            let mut alone = self.alone.borrow_mut();
            alone.retain(|alone| alone.connection.is_open());
            alone.iter().position(|alone| alone.place == *place).map(|at| alone.swap_remove(at))
        };
        match waits {
            Some(alone) => Ok(alone),
            None => Ok(Alone { connection: self.connect(place, None).await?, place: place.clone() }),
        }
    }

    /// Keeps a connection whose command ended.
    fn give_back(&self, alone: Alone) {
        let mut kept = self.alone.borrow_mut();
        if kept.len() < MOST_ALONE && !self.is_closed.get() {
            kept.push(alone);
        } else {
            alone.close();
        }
    }

    /// Asks one server something, on a connection that ends then.
    async fn ask(&self, node: &Node, command: &[&[u8]], login: Login<'_>) -> Result<Value, Error> {
        let limit = Limit::after(Some(CONNECT));
        let link = Link::connect(&node.host, node.port, limit, None).await?;
        let link = match &self.options.tls {
            Some(tls) => Box::pin(link.secure(&node.host, tls.clone(), limit)).await?,
            None => link,
        };
        let connection = Connection::open(link, login, None).await?;
        let command = command.iter().map(|arg| arg.to_vec()).collect();
        let alone = Alone { connection, place: Place::Tcp(node.clone()) };
        let answer = limit.on("read", async { Ok(alone.run(&[command]).await) }).await;
        alone.close();
        Ok(answer??.pop().unwrap_or(Value::Null))
    }

    /// The master, which the Sentinels say when it is not known.
    async fn find_master(&self, name: &str, sentinels: &[Node]) -> Result<Node, Error> {
        let _pass = self.finds.enter().await;
        if let Some(node) = self.master.borrow().clone() {
            return Ok(node);
        }
        let mut sentinels = sentinels.to_vec();
        let send = async |node: &Node, command: &[&[u8]]| {
            // The credentials are those of the master, and no Sentinel gets them.
            let login = if command == [b"ROLE"] { self.login() } else { Login::default() };
            self.ask(node, command, login).await.map_err(|error| error.to_string())
        };
        let found = sentinel::master(&mut sentinels, name, send).await.map_err(Error::NoMaster)?;
        self.master.replace(Some(found.clone()));
        Ok(found)
    }

    /// Reads the slots from the first node that answers: those that are known, and the one of the options.
    async fn find_slots(&self, first: &Node) -> Result<(), Error> {
        let _pass = self.finds.enter().await;
        if self.slots.borrow().is_some() {
            return Ok(());
        }
        let command = [b"CLUSTER".to_vec(), b"SLOTS".to_vec()].to_vec();
        let mut nodes: Vec<Node> = self.seats.borrow().keys().filter_map(Place::node).cloned().collect();
        nodes.push(first.clone());
        let mut last = Error::NoNode(0);
        for node in nodes {
            let asked = async {
                let connection = self.shared(&Place::Tcp(node.clone())).await?;
                self.one(&connection, &command).await
            };
            match asked.await {
                Ok(Outcome::Reply(Value::Error(error))) => last = Error::Server(error),
                Ok(Outcome::Reply(reply)) => match Slots::read(&reply, &node) {
                    Some(slots) => {
                        self.slots.replace(Some(slots));
                        return Ok(());
                    }
                    None => last = Error::Protocol(crate::resp3::Error::Malformed),
                },
                Ok(Outcome::Failed(error)) | Err(error) => last = error,
                Ok(Outcome::Unsent) => {}
            }
        }
        Err(last)
    }

    async fn one(&self, connection: &Rc<Connection>, command: &Command) -> Result<Outcome, Error> {
        match connection.send(std::slice::from_ref(command)).pop().map(Pending::outcome) {
            Some(outcome) => Ok(outcome.await),
            None => Err(Error::Closed),
        }
    }

    /// Where a command goes.
    async fn place_of(&self, command: Option<&Command>) -> Result<Place, Error> {
        let first = match &self.options.servers {
            Servers::One(place) => return Ok(place.clone()),
            Servers::Sentinel(name, sentinels) => {
                let known = self.master.borrow().clone();
                let node = match known {
                    Some(node) => node,
                    None => self.find_master(name, sentinels).await?,
                };
                return Ok(Place::Tcp(node));
            }
            Servers::Cluster(first) => first,
        };
        let args: Vec<&[u8]> = command.into_iter().flatten().map(Vec::as_slice).collect();
        let slot = first_key(&args).map(slot);
        if self.slots.borrow().is_none() {
            self.find_slots(first).await?;
        }
        let slots = self.slots.borrow();
        let node = match slot {
            Some(slot) => slots.as_ref().and_then(|slots| slots.get(slot)).ok_or(Error::NoNode(slot))?,
            None => slots.as_ref().and_then(|slots| slots.nodes().first()).unwrap_or(first),
        };
        Ok(Place::Tcp(node.clone()))
    }

    /// Runs a command and gives its reply.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn run(&self, command: Command) -> Result<Value, Error> {
        if let Some(name) = changes_connection(&command) {
            return Err(Error::Refused(name));
        }
        let blocks = blocks(&command);
        let mut replies = self.deliver(vec![command], blocks).await?;
        match replies.pop() {
            Some(Value::Error(error)) => Err(Error::Server(error)),
            reply => Ok(reply.unwrap_or(Value::Null)),
        }
    }

    /// Runs a script by its digest, and with its source when the server does not have it (037 `RedisScript.run`). The
    /// command is `EVAL`, the source and the rest.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn script(&self, eval: Command) -> Result<Value, Error> {
        match self.run(by_digest(&eval)).await {
            Err(Error::Server(error)) if error.code == "NOSCRIPT" => self.run(eval).await,
            ended => ended,
        }
    }

    /// Runs `MULTI`, the commands and `EXEC`, on the node of the first key.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]; a command that the server refused stops them all.
    pub async fn transaction(&self, commands: Vec<Command>) -> Result<Option<Vec<Value>>, Error> {
        if let Some(name) = commands.iter().find_map(changes_connection) {
            return Err(Error::Refused(name));
        }
        committed(self.deliver(in_transaction(commands), false).await?)
    }

    /// Runs commands that share the writes of this tick, and gives the reply or the error of each one.
    pub async fn pipeline(&self, commands: Vec<Command>) -> Vec<Value> {
        let runs = commands.into_iter().map(|command| self.run(command));
        let replies = all(runs.collect()).await;
        replies.into_iter().map(|reply| reply.unwrap_or_else(|error| Value::Error(as_reply(&error)))).collect()
    }

    /// Sends commands that go together until they have their replies.
    async fn deliver(&self, commands: Vec<Command>, needs_own: bool) -> Result<Vec<Value>, Error> {
        let mut asks: Option<Node> = None;
        // The command of a transaction with a key decides for all of them.
        let args = |command: &Command| first_key(&command.iter().map(Vec::as_slice).collect::<Vec<_>>()).is_some();
        let decides = commands.iter().find(|command| args(command)).or(commands.first()).cloned();
        let until = Instant::now() + SEARCH;
        for attempts in 0..=MOST_ATTEMPTS {
            if self.is_closed.get() {
                return Err(Error::Closed);
            }
            let is_asking = asks.is_some();
            let found = match asks.take() {
                Some(node) => Ok(Place::Tcp(node)),
                None => self.place_of(decides.as_ref()).await,
            };
            let sent = match found {
                Ok(place) => self.attempt(&place, &commands, needs_own, is_asking).await.map(|sent| (place, sent)),
                Err(error) => Err(error),
            };
            let (place, outcomes) = match sent {
                Ok(sent) => sent,
                Err(error) => {
                    self.wait_for_another(error, attempts, until).await?;
                    continue;
                }
            };
            let Some(replies) = self.checked(&place, outcomes)? else { continue };
            let error =
                replies.iter().find_map(|reply| if let Value::Error(error) = reply { Some(error) } else { None });
            match error.map_or(Step::Fail, |error| self.next_step(error, &place, attempts)) {
                Step::Moved(slot, node) => self.moved(slot, node),
                Step::Ask(node) => asks = Some(node),
                Step::Wait(millis) => pause(Duration::from_millis(millis.into())).await,
                Step::Fail => return Ok(replies),
            }
        }
        Err(Error::NoNode(0))
    }

    /// Waits before another server is looked for, after nothing was sent because of `error`.
    ///
    /// # Errors
    ///
    /// `error`, when no other server can take the place of that one or none did before `until`.
    async fn wait_for_another(&self, error: Error, attempts: u32, until: Instant) -> Result<(), Error> {
        let may_change = match error {
            Error::Net(_) => !matches!(self.options.servers, Servers::One(_)),
            Error::NoMaster(sentinel::Error::NotMaster(_)) => true,
            _ => false,
        };
        if !may_change || attempts >= MOST_ATTEMPTS || Instant::now() >= until {
            return Err(error);
        }
        pause(Duration::from_millis(wait(attempts).into())).await;
        Ok(())
    }

    /// What to do after the server at `place` gave `error` to commands that were sent again `attempts` times.
    fn next_step(&self, error: &ServerError, place: &Place, attempts: u32) -> Step {
        match (&self.options.servers, place) {
            (Servers::Cluster(_), Place::Tcp(node)) => step(error, node, attempts),
            // The server is not the master any more, and it did nothing.
            (Servers::Sentinel(..), _) if error.code == "READONLY" && attempts < MOST_ATTEMPTS => {
                Step::Wait(wait(attempts))
            }
            _ => Step::Fail,
        }
    }

    /// Sends the commands once to a server.
    async fn attempt(
        &self,
        place: &Place,
        commands: &[Command],
        needs_own: bool,
        is_asking: bool,
    ) -> Result<Vec<Outcome>, Error> {
        let mut sent = commands.to_vec();
        if is_asking {
            sent.insert(0, vec![b"ASKING".to_vec()]);
        }
        let connected = if needs_own {
            self.own(place).await.map(|alone| (Rc::clone(&alone.connection), Some(alone)))
        } else {
            self.shared(place).await.map(|connection| (connection, None))
        };
        let (connection, alone) = connected.inspect_err(|_| self.forget(place))?;
        let mut outcomes = Vec::with_capacity(sent.len());
        // A command that nobody waits for any more would leave the connection busy in the server.
        let mut guard = CloseUnlessDone(alone.is_some().then(|| Rc::clone(&connection)));
        for pending in connection.send(&sent) {
            outcomes.push(pending.outcome().await);
        }
        guard.0.take();
        if let Some(alone) = alone {
            self.give_back(alone);
        }
        if is_asking {
            outcomes.remove(0);
        }
        Ok(outcomes)
    }

    /// The replies of an attempt, or nothing when the commands did not leave.
    fn checked(&self, place: &Place, outcomes: Vec<Outcome>) -> Result<Option<Vec<Value>>, Error> {
        let mut replies = Vec::with_capacity(outcomes.len());
        for outcome in outcomes {
            match outcome {
                Outcome::Reply(value) => {
                    if let Value::Error(error) = &value
                        && error.code == "READONLY"
                    {
                        self.forget(place);
                    }
                    replies.push(value);
                }
                Outcome::Failed(error) => {
                    self.forget(place);
                    return Err(error);
                }
                Outcome::Unsent if replies.is_empty() => {
                    self.forget(place);
                    return Ok(None);
                }
                Outcome::Unsent => return Err(Error::Closed),
            }
        }
        Ok(Some(replies))
    }

    /// Asks again where the master and the slots are, after a server failed.
    fn forget(&self, place: &Place) {
        if self.master.borrow().as_ref() == place.node() {
            self.master.take();
        }
        self.slots.take();
    }

    /// Notes that a slot moved.
    fn moved(&self, slot: u16, node: Node) {
        if let Some(slots) = self.slots.borrow_mut().as_mut() {
            slots.moved(slot, node);
        }
    }

    /// A connection for a part of the program, which gives it back or closes it.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn hold(&self, keys: Vec<Vec<u8>>) -> Result<Alone, Error> {
        let watch: Command = [vec![b"WATCH".to_vec()], keys].concat();
        let until = Instant::now() + SEARCH;
        for attempts in 0..=MOST_ATTEMPTS {
            let alone = match self.alone_for(&watch).await {
                Ok(alone) => alone,
                Err(error) => {
                    self.wait_for_another(error, attempts, until).await?;
                    continue;
                }
            };
            let Some(Value::Error(error)) = alone.run(std::slice::from_ref(&watch)).await?.pop() else {
                return Ok(alone);
            };
            alone.close();
            match self.next_step(&error, &alone.place, attempts) {
                Step::Moved(slot, node) => self.moved(slot, node),
                Step::Wait(millis) => pause(Duration::from_millis(millis.into())).await,
                // The keys of a transaction cannot be in two nodes.
                Step::Ask(_) | Step::Fail => return Err(Error::Server(error)),
            }
        }
        Err(Error::NoNode(0))
    }

    /// A new connection to the server where `command` goes.
    async fn alone_for(&self, command: &Command) -> Result<Alone, Error> {
        let place = self.place_of(Some(command)).await?;
        let connection = self.connect(&place, None).await.inspect_err(|_| self.forget(&place))?;
        Ok(Alone { connection, place })
    }

    /// Subscribes to topics, and gives the number of the subscriber when the server confirms them.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn subscribe(&self, topics: BTreeSet<Topic>) -> Result<i64, Error> {
        let place = self.place_of(None).await?;
        let pushes: Rc<dyn Pushes> = Rc::<Subscriptions>::clone(&self.subscriptions);
        let connected = self.sit(&self.hears, &place, Some(pushes)).await;
        let connection = connected.inspect_err(|_| self.forget(&place))?;
        let (id, new) = self.subscriptions.add(topics);
        for (how, names) in by_kind(new, [Subscription::Subscribe, Subscription::PatternSubscribe]) {
            let error = match connection.subscribe(how, &names).outcome().await {
                Outcome::Reply(Value::Error(error)) => Error::Server(error),
                Outcome::Reply(_) => continue,
                Outcome::Unsent => Error::Closed,
                Outcome::Failed(error) => error,
            };
            self.subscriptions.remove(id);
            return Err(error);
        }
        Ok(id)
    }

    /// The next message of a subscriber, or nothing when it has ended.
    ///
    /// # Errors
    ///
    /// The [`Error`] that ended the subscription.
    pub async fn next_message(&self, id: i64) -> Result<Option<Message>, Error> {
        self.subscriptions.next(id).await
    }

    /// Ends a subscriber.
    pub fn unsubscribe(&self, id: i64) {
        let left = self.subscriptions.remove(id);
        let Some(connection) = self.hears.open() else { return };
        for (how, names) in by_kind(left, [Subscription::Unsubscribe, Subscription::PatternUnsubscribe]) {
            // Nobody waits for the confirmation.
            drop(connection.subscribe(how, &names));
        }
    }

    /// Closes the connections. The commands without a reply fail.
    pub fn close(&self) {
        self.is_closed.set(true);
        let seats = self.seats.take();
        let shared = seats.values().flat_map(|seats| seats.iter()).chain([&self.hears]);
        shared.filter_map(Seat::open).for_each(|connection| connection.end(&Error::Closed));
        self.alone.take().iter().for_each(Alone::close);
    }
}

/// Runs operations at once, and gives what each one gives in their order.
async fn all<T>(operations: Vec<impl Future<Output = T>>) -> Vec<T> {
    let mut going: Vec<_> = operations.into_iter().map(|operation| (Box::pin(operation), None)).collect();
    poll_fn(|context| {
        let mut is_over = true;
        for (operation, ended) in going.iter_mut().filter(|(_, ended)| ended.is_none()) {
            match operation.as_mut().poll(context) {
                Poll::Ready(value) => *ended = Some(value),
                Poll::Pending => is_over = false,
            }
        }
        if is_over { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
    going.into_iter().filter_map(|(_, ended)| ended).collect()
}

/// An error among the replies of several commands.
fn as_reply(error: &Error) -> ServerError {
    if let Error::Server(error) = error {
        return error.clone();
    }
    ServerError { code: error.code().to_owned(), message: format!("{} {error}", error.code()) }
}

/// Closes a connection when who waits for its reply goes away.
struct CloseUnlessDone(Option<Rc<Connection>>);

impl Drop for CloseUnlessDone {
    fn drop(&mut self) {
        if let Some(connection) = self.0.take() {
            connection.end(&Error::Closed);
        }
    }
}

impl Place {
    fn node(&self) -> Option<&Node> {
        if let Self::Tcp(node) = self { Some(node) } else { None }
    }
}

/// The names of the topics that are not patterns and of those that are, without the empty lists.
fn by_kind(topics: Vec<Topic>, [plain, pattern]: [Subscription; 2]) -> Vec<(Subscription, Vec<String>)> {
    let (patterns, channels): (Vec<Topic>, Vec<Topic>) = topics.into_iter().partition(|(is_pattern, _)| *is_pattern);
    let names = |topics: Vec<Topic>| topics.into_iter().map(|(_, name)| name).collect::<Vec<_>>();
    [(plain, names(channels)), (pattern, names(patterns))].into_iter().filter(|(_, names)| !names.is_empty()).collect()
}

/// `EVALSHA` for an `EVAL`.
#[must_use]
pub fn by_digest(eval: &Command) -> Command {
    let mut command = eval.clone();
    if let [name, source, ..] = command.as_mut_slice() {
        *name = b"EVALSHA".to_vec();
        let digest = sha1(source);
        *source = digest.iter().flat_map(|byte| format!("{byte:02x}").into_bytes()).collect();
    }
    command
}

/// The commands between `MULTI` and `EXEC`.
#[must_use]
pub fn in_transaction(commands: Vec<Command>) -> Vec<Command> {
    [vec![vec![b"MULTI".to_vec()]], commands, vec![vec![b"EXEC".to_vec()]]].concat()
}

/// What a transaction gave: the reply of `EXEC`, or nothing when a key that was watched changed.
///
/// # Errors
///
/// [`Error::Server`] for the first command that the server refused.
pub fn committed(mut replies: Vec<Value>) -> Result<Option<Vec<Value>>, Error> {
    let refused = replies.iter().position(|reply| matches!(reply, Value::Error(_)));
    match refused.map(|at| replies.swap_remove(at)).or_else(|| replies.pop()) {
        Some(Value::Error(error)) => Err(Error::Server(error)),
        Some(Value::Array(values)) => Ok(Some(values)),
        _ => Ok(None),
    }
}
