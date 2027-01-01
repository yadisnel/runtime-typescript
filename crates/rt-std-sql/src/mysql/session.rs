//! A connection: who the client is, and the queries, one after another.

use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;

use crate::mysql::password::{CACHING_SHA2, NATIVE, NONCE, proof};
use crate::mysql::types::encode;
use crate::mysql::wire::{
    Column, Decoder, Malformed, Reader, ServerError, bytes, read_column, read_error, read_finish, read_row,
};
use crate::row::Row;
use crate::value::{Mismatch, Value};

/// How many statements a connection keeps ready.
const MOST_STATEMENTS: usize = 256;
/// `utf8mb4`, which MySQL and MariaDB know by this number.
const UTF8: u8 = 45;
/// The largest packet that this client takes.
const LONGEST: u32 = 1 << 30;

/// What a client and a server say that they can do, from the group of capabilities of the source of MySQL.
mod can {
    /// The count of an `UPDATE` is that of the rows that it found, as in the other databases.
    pub const FOUND_ROWS: u32 = 1 << 1;
    pub const LONG_FLAG: u32 = 1 << 2;
    pub const CONNECT_WITH_DB: u32 = 1 << 3;
    pub const PROTOCOL_41: u32 = 1 << 9;
    pub const SSL: u32 = 1 << 11;
    pub const TRANSACTIONS: u32 = 1 << 13;
    pub const SECURE_CONNECTION: u32 = 1 << 15;
    pub const MULTI_STATEMENTS: u32 = 1 << 16;
    pub const MULTI_RESULTS: u32 = 1 << 17;
    pub const PS_MULTI_RESULTS: u32 = 1 << 18;
    pub const PLUGIN_AUTH: u32 = 1 << 19;
    pub const DEPRECATE_EOF: u32 = 1 << 24;
    /// Without these the client does not go on. MySQL 5.7 and MariaDB 10.2 have them.
    pub const NEEDED: u32 = PROTOCOL_41 | TRANSACTIONS | SECURE_CONNECTION | PLUGIN_AUTH | DEPRECATE_EOF;
    pub const WANTED: u32 = NEEDED | FOUND_ROWS | LONG_FLAG | MULTI_STATEMENTS | MULTI_RESULTS | PS_MULTI_RESULTS;
}

/// The commands.
mod command {
    pub const QUIT: u8 = 1;
    pub const QUERY: u8 = 3;
    pub const PREPARE: u8 = 0x16;
    pub const EXECUTE: u8 = 0x17;
    pub const CLOSE: u8 = 0x19;
}

const IN_TRANSACTION: u16 = 1;
const MORE_RESULTS: u16 = 8;
/// The errors of a statement that the server does not have any more, and of one that has to be prepared again.
const STALE: [u16; 2] = [1243, 1615];
/// Two transactions waited for each other, and the server undid the whole of this one.
const DEADLOCK: u16 = 1213;
/// What ends a transaction.
const COMMIT: &str = "commit";
const ROLLBACK: &str = "rollback";

/// Whether the connection has TLS.
pub use crate::postgres::session::Tls;

/// Who the client is and what it asks for.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// The user.
    pub user: String,
    /// The password, or nothing.
    pub password: String,
    /// The database.
    pub database: Option<String>,
    /// Whether it has TLS.
    pub tls: Tls,
}

/// Why the connection is of no use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server has no TLS, and the client needs it.
    TlsRequired,
    /// The server is older than MySQL 5.7 and MariaDB 10.2.
    OldServer,
    /// The server asks for the password with this plugin, which the client does not have.
    UnknownAuth(String),
    /// The server asks for the password as it is, and the connection has no TLS.
    PasswordNeedsTls,
    /// The server ended the connection, with its reason.
    Server(Box<ServerError>),
    /// Bytes that are not of the protocol, or that came before their time.
    Malformed,
}

impl From<Malformed> for Error {
    fn from(_: Malformed) -> Self {
        Self::Malformed
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::TlsRequired => f.write_str("the server of MySQL has no TLS, and the options ask for it"),
            Error::OldServer => f.write_str("the server is older than MySQL 5.7 and MariaDB 10.2"),
            Error::UnknownAuth(name) => write!(f, "the server of MySQL asks for the password with {name:?}"),
            Error::PasswordNeedsTls => {
                f.write_str("the server of MySQL asks for the password as it is, which needs TLS")
            }
            Error::Server(error) => error.fmt(f),
            Error::Malformed => Malformed.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// Why a query failed. The connection goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The server refused it.
    Server(Box<ServerError>),
    /// The parameter in this place, from 0, is of a type that the server does not have.
    Parameter(usize),
    /// The query has another number of parameters.
    Count {
        /// How many the query has.
        wanted: usize,
        /// How many there were.
        given: usize,
    },
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Server(error) => error.fmt(f),
            Failure::Parameter(at) => write!(f, "the parameter {}: {Mismatch}", at + 1),
            Failure::Count { wanted, given } => write!(f, "the query has {wanted} parameters, and {given} were given"),
        }
    }
}

impl std::error::Error for Failure {}

/// What happened. The number is that of [`Session::query`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Write the output, start TLS and call [`Session::secured`].
    StartTls,
    /// The connection takes queries.
    Ready,
    /// How many parameters a query of [`Session::describe`] takes, and the columns that it gives.
    Described(u64, usize, Vec<Column>),
    /// The rows of a query come now, with these columns. A procedure can give several results.
    Started(u64, Rc<[Column]>),
    /// A row.
    Row(u64, Row),
    /// A query ended.
    Done {
        /// The number of the query.
        id: u64,
        /// How many rows it read or changed.
        rows: u64,
        /// The number that `AUTO_INCREMENT` gave to the first new row.
        last_id: Option<u64>,
    },
    /// A query failed.
    Failed(u64, Failure),
}

/// What the connection does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// It waits for the first packet.
    Greeting,
    /// TLS starts.
    Securing,
    /// It says who it is.
    Entering,
    /// It takes queries.
    Open,
}

/// The answer that comes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Queued,
    Preparing,
    /// The parameters and the columns of a new statement, which are still to come.
    Defining(u32),
    /// The first packet of a result.
    Running,
    /// So many columns, and those that came.
    Columns(usize, Vec<Column>),
    Rows(Rc<[Column]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Query,
    /// A query that the server only describes.
    Description,
    /// Several statements without parameters, whose rows nobody reads.
    Script,
}

struct Query {
    id: u64,
    kind: Kind,
    text: Rc<str>,
    parameters: Vec<Value>,
    step: Step,
    statement: Statement,
    /// The parameters and the columns of a statement that is described.
    defined: Vec<Column>,
    rows: u64,
    last_id: u64,
    /// Whether nothing of it ran yet, and it was not prepared again.
    can_retry: bool,
}

/// A statement that the server has ready.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Statement {
    number: u32,
    parameters: usize,
}

/// A connection.
pub struct Session {
    config: Config,
    phase: Phase,
    decoder: Decoder,
    output: Vec<u8>,
    events: VecDeque<Event>,
    is_secure: bool,
    version: String,
    thread: u32,
    /// The plugin of the server and its random text.
    plugin: String,
    nonce: Vec<u8>,
    status: u16,
    /// The deadlock that undid the transaction that the program has open.
    undone: Option<Box<ServerError>>,
    queries: VecDeque<Query>,
    /// The statements that the server has, from the one that was used the longest time ago.
    statements: VecDeque<(Rc<str>, Statement)>,
    last: u64,
}

impl Session {
    /// A new connection. The server speaks first.
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            config,
            phase: Phase::Greeting,
            decoder: Decoder::default(),
            output: Vec::new(),
            events: VecDeque::new(),
            is_secure: false,
            version: String::new(),
            thread: 0,
            plugin: String::new(),
            nonce: Vec::new(),
            status: 0,
            undone: None,
            queries: VecDeque::new(),
            statements: VecDeque::new(),
            last: 0,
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

    /// The version of the server, as it says it.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The query that stops the one that runs here, to run in another connection.
    #[must_use]
    pub fn cancel_query(&self) -> String {
        format!("KILL QUERY {}", self.thread)
    }

    /// Whether a transaction was open after the last query that ended.
    #[must_use]
    pub fn is_in_transaction(&self) -> bool {
        self.status & IN_TRANSACTION != 0
    }

    /// How many queries have not ended.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.queries.len()
    }

    /// Goes on after TLS started.
    pub fn secured(&mut self) {
        self.is_secure = true;
        self.enter();
    }

    fn write(&mut self, body: &[u8]) {
        self.decoder.write(body, &mut self.output);
    }

    /// Writes a command, which starts to count the packets again.
    fn command(&mut self, command: u8, body: &[u8]) {
        self.decoder.sequence = 0;
        self.write(&[&[command], body].concat());
    }

    /// The start of the answer of the client, which is also what asks for TLS.
    fn head(&self) -> Vec<u8> {
        let mut flags = can::WANTED;
        if self.config.database.is_some() {
            flags |= can::CONNECT_WITH_DB;
        }
        if self.config.tls != Tls::Off && (self.is_secure || self.phase == Phase::Securing) {
            flags |= can::SSL;
        }
        let mut out = flags.to_le_bytes().to_vec();
        out.extend_from_slice(&LONGEST.to_le_bytes());
        out.push(UTF8);
        out.extend_from_slice(&[0; 23]);
        out
    }

    fn greeting(&mut self, body: &[u8]) -> Result<(), Error> {
        let mut body = Reader(body);
        match body.u8()? {
            10 => {}
            0xFF => return Err(Error::Server(read_error(body.0)?)),
            _ => return Err(Error::OldServer),
        }
        self.version = String::from_utf8_lossy(body.until_zero()).into_owned();
        self.thread = body.u32()?;
        self.nonce = body.take(8)?.to_vec();
        body.take(1)?;
        let low = body.u16()?;
        // The character set and the state.
        body.take(3)?;
        let flags = u32::from(low) | u32::from(body.u16()?) << 16;
        if flags & can::NEEDED != can::NEEDED {
            return Err(Error::OldServer);
        }
        // The length of the random text, and ten zeros, where MariaDB has more that it can do.
        body.take(11)?;
        self.nonce.extend_from_slice(body.take(NONCE - 8)?);
        body.take(1)?;
        self.plugin = String::from_utf8_lossy(body.until_zero()).into_owned();
        if self.config.tls == Tls::Off || (flags & can::SSL == 0 && self.config.tls == Tls::Prefer) {
            self.enter();
            return Ok(());
        }
        if flags & can::SSL == 0 {
            return Err(Error::TlsRequired);
        }
        self.phase = Phase::Securing;
        let head = self.head();
        self.write(&head);
        self.events.push_back(Event::StartTls);
        Ok(())
    }

    fn enter(&mut self) {
        self.phase = Phase::Entering;
        // A server whose first plugin is another one asks again with that of the user.
        if self.plugin != NATIVE {
            CACHING_SHA2.clone_into(&mut self.plugin);
        }
        let proof = proof(&self.plugin, &self.config.password, &self.nonce).unwrap_or_default();
        let mut out = self.head();
        let config = &self.config;
        // A zero ends a text, so what comes after it would be another field.
        out.extend(config.user.bytes().filter(|byte| *byte != 0));
        out.push(0);
        // The proof has 32 bytes at most, and its length goes in one.
        bytes(&mut out, &proof);
        if let Some(database) = &config.database {
            out.extend(database.bytes().filter(|byte| *byte != 0));
            out.push(0);
        }
        out.extend_from_slice(self.plugin.as_bytes());
        out.push(0);
        self.write(&out);
    }

    fn authenticate(&mut self, body: &[u8]) -> Result<(), Error> {
        match body {
            [0, finish @ ..] => {
                self.status = read_finish(finish)?.status;
                self.phase = Phase::Open;
                // The values of `timestamp` come on the clock of the connection.
                self.add("SET time_zone = '+00:00'", Vec::new(), Kind::Script, 0);
            }
            [0xFF, error @ ..] => return Err(Error::Server(read_error(error)?)),
            [0xFE, rest @ ..] => {
                let mut rest = Reader(rest);
                let plugin = String::from_utf8_lossy(rest.until_zero()).into_owned();
                let nonce = rest.0.get(..NONCE);
                let Some(proof) = proof(&plugin, &self.config.password, nonce.unwrap_or_default()) else {
                    return Err(Error::UnknownAuth(plugin));
                };
                nonce.ok_or(Error::Malformed)?;
                self.plugin = plugin;
                self.write(&proof);
            }
            // The server knew the proof, and its `OK` comes after this one.
            [1, 3] if self.plugin == CACHING_SHA2 => {}
            [1, 4] if self.plugin == CACHING_SHA2 => {
                // The server gives a key for this without TLS, and nothing says that the key is its own.
                if !self.is_secure {
                    return Err(Error::PasswordNeedsTls);
                }
                let password = [self.config.password.as_bytes(), &[0]].concat();
                self.write(&password);
            }
            _ => return Err(Error::Malformed),
        }
        Ok(())
    }

    /// Says goodbye.
    pub fn close(&mut self) {
        self.command(command::QUIT, &[]);
    }

    /// Runs a query with its parameters, after the ones before it.
    pub fn query(&mut self, text: &str, parameters: Vec<Value>) -> u64 {
        self.last += 1;
        self.add(text, parameters, Kind::Query, self.last);
        self.last
    }

    /// Asks for the types of a query, which does not run.
    pub fn describe(&mut self, text: &str) -> u64 {
        self.last += 1;
        self.add(text, Vec::new(), Kind::Description, self.last);
        self.last
    }

    /// Runs several statements in a text, as those of a migration. The rows of any of them are not read.
    pub fn script(&mut self, text: &str) -> u64 {
        self.last += 1;
        self.add(text, Vec::new(), Kind::Script, self.last);
        self.last
    }

    fn add(&mut self, text: &str, parameters: Vec<Value>, kind: Kind, id: u64) {
        let query = Query {
            id,
            kind,
            text: text.into(),
            parameters,
            step: Step::Queued,
            statement: Statement::default(),
            defined: Vec::new(),
            rows: 0,
            last_id: 0,
            can_retry: kind == Kind::Query,
        };
        // The first query is that of the connection itself, before those that wait for it.
        if id == 0 {
            self.queries.push_front(query);
        } else {
            self.queries.push_back(query);
        }
        self.send();
    }

    /// Sends the first query when nothing runs.
    fn send(&mut self) {
        while self.phase == Phase::Open {
            let Some(query) = self.queries.front_mut().filter(|query| query.step == Step::Queued) else { return };
            let text = Rc::clone(&query.text);
            if let Some(error) = &self.undone
                && ![COMMIT, ROLLBACK].iter().any(|end| text.eq_ignore_ascii_case(end))
            {
                // The server has no transaction now, so it would keep this by itself.
                self.events.push_back(Event::Failed(query.id, Failure::Server(error.clone())));
                self.queries.pop_front();
                continue;
            }
            if query.kind == Kind::Script {
                query.step = Step::Running;
                return self.command(command::QUERY, text.as_bytes());
            }
            // A statement that is ready does not say its columns again before it runs.
            let place = self.statements.iter().position(|(known, _)| *known == text);
            let Some(place) = place.filter(|_| query.kind == Kind::Query) else {
                query.step = Step::Preparing;
                return self.command(command::PREPARE, text.as_bytes());
            };
            if let Some(entry) = self.statements.remove(place) {
                query.statement = entry.1;
                self.statements.push_back(entry);
            }
            self.execute();
        }
    }

    /// Runs the first query, whose statement is ready. A query that cannot go fails here.
    fn execute(&mut self) {
        let Some(query) = self.queries.front_mut() else { return };
        match write_parameters(&query.parameters, query.statement) {
            Ok(body) => {
                query.step = Step::Running;
                self.command(command::EXECUTE, &body);
            }
            Err(failure) => {
                self.events.push_back(Event::Failed(query.id, failure));
                self.queries.pop_front();
            }
        }
    }

    /// What to do next, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]. The connection is of no use then, and the query that runs may have run.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Ok(Some(event));
            }
            if self.phase == Phase::Securing {
                // What comes before TLS can be of anyone on the way.
                return if self.decoder.is_empty() { Ok(None) } else { Err(Error::Malformed) };
            }
            if self.phase == Phase::Open && self.queries.is_empty() {
                // A server that closes the connection says why, and it counts its packets from where it wants.
                self.decoder.accept_any_number();
            }
            let Some(packet) = self.decoder.next_packet()? else { return Ok(None) };
            match self.phase {
                Phase::Greeting => self.greeting(&packet)?,
                Phase::Entering => self.authenticate(&packet)?,
                _ => self.answer(packet)?,
            }
        }
    }

    /// An answer to the first query.
    fn answer(&mut self, packet: Vec<u8>) -> Result<(), Error> {
        let first = *packet.first().ok_or(Error::Malformed)?;
        let Some(query) = self.queries.front_mut().filter(|query| query.step != Step::Queued) else {
            // A server that closes the connection says why when nobody asks.
            return Err(if first == 0xFF { Error::Server(read_error(&packet[1..])?) } else { Error::Malformed });
        };
        let id = query.id;
        match &mut query.step {
            Step::Preparing | Step::Running | Step::Rows(_) if first == 0xFF => {
                let error = read_error(&packet[1..])?;
                self.failed(error)?;
            }
            Step::Preparing if first == 0 => {
                let (statement, count) = read_prepared(&packet[1..])?;
                query.statement = statement;
                self.define(count);
            }
            Step::Defining(left) => {
                let column = read_column(&packet)?;
                if query.kind == Kind::Description {
                    query.defined.push(column);
                }
                let left = *left - 1;
                self.define(left);
            }
            Step::Running if first == 0 => self.finish(&packet)?,
            Step::Running => query.step = Step::Columns(read_count(&packet)?, Vec::new()),
            Step::Columns(count, columns) => {
                columns.push(read_column(&packet)?);
                if columns.len() == *count {
                    let columns: Rc<[Column]> = std::mem::take(columns).into();
                    query.step = Step::Rows(Rc::clone(&columns));
                    if query.kind != Kind::Script {
                        self.events.push_back(Event::Started(id, columns));
                    }
                }
            }
            // A text of a script can start with the same byte when it is longer than a part of a packet.
            Step::Rows(_) if first == 0xFE && packet.len() < 0xFF_FFFF => self.finish(&packet)?,
            Step::Rows(_) if query.kind == Kind::Script => {}
            Step::Rows(columns) if first == 0 => {
                query.rows += 1;
                let row = read_row(packet, columns)?;
                self.events.push_back(Event::Row(id, row));
            }
            _ => return Err(Error::Malformed),
        }
        Ok(())
    }

    /// So many definitions of a new statement are still to come. After the last one it is ready.
    fn define(&mut self, left: u32) {
        let Some(query) = self.queries.front_mut() else { return };
        if left > 0 {
            query.step = Step::Defining(left);
            return;
        }
        if query.kind == Kind::Description {
            let Statement { number, parameters } = query.statement;
            let columns = query.defined.split_off(parameters.min(query.defined.len()));
            self.events.push_back(Event::Described(query.id, parameters, columns));
            self.queries.pop_front();
            self.command(command::CLOSE, &number.to_le_bytes());
            return self.send();
        }
        self.statements.push_back((Rc::clone(&query.text), query.statement));
        if self.statements.len() > MOST_STATEMENTS {
            self.forget(0);
        }
        self.execute();
        self.send();
    }

    /// The end of a result, and of the query when there are no more.
    fn finish(&mut self, packet: &[u8]) -> Result<(), Error> {
        let finish = read_finish(&packet[1..])?;
        self.status = finish.status;
        let Some(query) = self.queries.front_mut() else { return Ok(()) };
        query.rows = query.rows.saturating_add(finish.rows);
        if finish.last_id != 0 {
            query.last_id = finish.last_id;
        }
        if finish.status & MORE_RESULTS != 0 {
            query.step = Step::Running;
            query.can_retry = false;
            return Ok(());
        }
        let (id, rows, last_id) = (query.id, query.rows, (query.last_id != 0).then_some(query.last_id));
        let undone = self.undone.take().filter(|_| query.text.eq_ignore_ascii_case(COMMIT));
        self.queries.pop_front();
        self.events.push_back(match undone {
            Some(error) => Event::Failed(id, Failure::Server(error)),
            None if id == 0 => Event::Ready,
            None => Event::Done { id, rows, last_id },
        });
        self.send();
        Ok(())
    }

    fn failed(&mut self, error: Box<ServerError>) -> Result<(), Error> {
        let Some(mut query) = self.queries.pop_front() else { return Ok(()) };
        if query.id == 0 {
            return Err(Error::Server(error));
        }
        // The server says this before the statement runs, so it can go again.
        let is_stale = query.step == Step::Running && STALE.contains(&error.number);
        if is_stale && let Some(place) = self.statements.iter().position(|(_, known)| *known == query.statement) {
            self.forget(place);
        }
        if is_stale && query.can_retry {
            query.can_retry = false;
            query.step = Step::Queued;
            self.queries.push_front(query);
        } else {
            if error.number == DEADLOCK && self.is_in_transaction() {
                self.undone = Some(error.clone());
            }
            self.events.push_back(Event::Failed(query.id, Failure::Server(error)));
        }
        self.send();
        Ok(())
    }

    /// Closes a statement in the server, which does not answer.
    fn forget(&mut self, place: usize) {
        if let Some((_, statement)) = self.statements.remove(place) {
            self.command(command::CLOSE, &statement.number.to_le_bytes());
        }
    }
}

/// A statement that the server prepared, and how many parameters and columns it describes after it.
fn read_prepared(body: &[u8]) -> Result<(Statement, u32), Malformed> {
    let mut body = Reader(body);
    let number = body.u32()?;
    let (columns, parameters) = (body.u16()?, body.u16()?);
    Ok((Statement { number, parameters: parameters.into() }, u32::from(columns) + u32::from(parameters)))
}

/// The body of the command that runs a statement.
fn write_parameters(parameters: &[Value], statement: Statement) -> Result<Vec<u8>, Failure> {
    if parameters.len() != statement.parameters {
        return Err(Failure::Count { wanted: statement.parameters, given: parameters.len() });
    }
    let mut out = statement.number.to_le_bytes().to_vec();
    // Without a cursor, and once.
    out.extend_from_slice(&[0, 1, 0, 0, 0]);
    if parameters.is_empty() {
        return Ok(out);
    }
    let mut nulls = vec![0; parameters.len().div_ceil(8)];
    let (mut kinds, mut values) = (Vec::new(), Vec::new());
    for (at, parameter) in parameters.iter().enumerate() {
        if *parameter == Value::Null {
            nulls[at / 8] |= 1 << (at % 8);
        }
        // The second byte says that a number has no sign.
        kinds.extend([encode(parameter, &mut values).map_err(|_| Failure::Parameter(at))?, 0]);
    }
    Ok([out, nulls, vec![1], kinds, values].concat())
}

/// How many columns the rows that come next have.
fn read_count(packet: &[u8]) -> Result<usize, Error> {
    let mut body = Reader(packet);
    let count = usize::try_from(body.length()?).map_err(|_| Error::Malformed)?;
    if count == 0 || !body.0.is_empty() { Err(Error::Malformed) } else { Ok(count) }
}
