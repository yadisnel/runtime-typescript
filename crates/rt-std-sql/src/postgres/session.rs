//! A connection: who the client is, and the queries that go one after another without waiting for each answer.

use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;

use crate::postgres::scram::{self, Binding, Scram};
use crate::postgres::types::{Encoded, encode, is_binary};
use crate::postgres::wire::{Auth, Column, Decoder, Malformed, Message, ServerError, message, text, value};
use crate::row::Row;
use crate::value::{Mismatch, Value};

const PROTOCOL: u32 = 3 << 16;
const SSL_REQUEST: u32 = 80_877_103;
const CANCEL_REQUEST: u32 = 80_877_102;

/// The bytes that ask a server for TLS before anything else.
pub(crate) fn tls_request() -> Vec<u8> {
    let mut out = Vec::new();
    message(&mut out, None, |out| out.extend_from_slice(&SSL_REQUEST.to_be_bytes()));
    out
}
/// How many statements a connection keeps ready.
const MOST_STATEMENTS: usize = 256;
/// The code of a statement that the server does not have any more, as after `DISCARD ALL`.
const UNKNOWN_STATEMENT: &str = "26000";
/// The code and the function of a statement whose columns changed after it was ready.
const CHANGED_STATEMENT: (&str, &str) = ("0A000", "RevalidateCachedQuery");

/// Whether the connection has TLS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tls {
    /// It has not.
    Off,
    /// It has when the server can.
    Prefer,
    /// It has, or there is no connection.
    Require,
}

/// Who the client is and what it asks for.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// The user.
    pub user: String,
    /// The password.
    pub password: Option<String>,
    /// The database, or `None` for that of the name of the user.
    pub database: Option<String>,
    /// The parameters of the session, such as `application_name` and `statement_timeout`.
    pub parameters: Vec<(String, String)>,
    /// Whether it has TLS.
    pub tls: Tls,
}

/// Why the connection is of no use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server has no TLS, and the client needs it.
    TlsRequired,
    /// The server asks for a password, and there is none.
    NoPassword,
    /// The server asks for a password in a way that this client does not have, or that shows it to others.
    UnknownAuth,
    /// The exchange of the password failed.
    Scram(scram::Error),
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

impl From<scram::Error> for Error {
    fn from(error: scram::Error) -> Self {
        Self::Scram(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::TlsRequired => f.write_str("the server of PostgreSQL has no TLS, and the options ask for it"),
            Error::NoPassword => f.write_str("the server of PostgreSQL asks for a password"),
            Error::UnknownAuth => {
                f.write_str("the server of PostgreSQL does not ask for the password with SCRAM-SHA-256")
            }
            Error::Scram(error) => error.fmt(f),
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
    /// The parameter in this place, from 0, does not go into the type that the server wants.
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
            Failure::Parameter(at) => write!(f, "the parameter ${}: {Mismatch}", at + 1),
            Failure::Count { wanted, given } => write!(f, "the query has {wanted} parameters, and {given} were given"),
        }
    }
}

impl std::error::Error for Failure {}

/// A statement that the server has ready.
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    name: String,
    /// The types of its parameters.
    pub parameters: Vec<u32>,
    /// The columns of its rows.
    pub columns: Vec<Column>,
}

/// What happened. The number is that of [`Session::query`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Write the output, start TLS and call [`Session::secured`].
    StartTls,
    /// The connection takes queries.
    Ready,
    /// What a query of [`Session::describe`] takes and gives.
    Described(u64, Rc<Statement>),
    /// The rows of a query come now, with these columns.
    Started(u64, Rc<Statement>),
    /// A row.
    Row(u64, Row),
    /// A `COPY` waits for its data: [`Session::copy`] and [`Session::end_copy`].
    CopyIn(u64),
    /// Some data of a `COPY`.
    CopyData(u64, Vec<u8>),
    /// A query ended, with the number of rows that it read or changed.
    Done(u64, u64),
    /// A query failed.
    Failed(u64, Failure),
    /// A notification: its channel and its text.
    Notification(String, String),
    /// A notice of the server.
    Notice(Box<ServerError>),
}

/// The state of the transaction of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transaction {
    /// There is none.
    None,
    /// It is open.
    Open,
    /// It failed, and it only takes its end.
    Failed,
}

/// What the connection does.
enum Phase {
    /// It asked for TLS.
    Asking,
    /// TLS starts.
    Securing,
    /// It says who it is.
    Entering(Option<Scram>),
    /// The server knows it, and has not said that it is ready.
    Entered,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Query,
    /// A query that the server only describes.
    Description,
    /// Several statements without parameters, whose rows nobody reads.
    Script,
    Copy,
}

/// How far a query is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Queued,
    /// The server says what types it has. The name is that of the statement.
    Describing(String),
    Executing(Option<Rc<Statement>>),
}

/// Whether a `COPY` takes data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copying {
    No,
    Open,
    Ended,
}

struct Query {
    id: u64,
    kind: Kind,
    text: Rc<str>,
    parameters: Vec<Value>,
    step: Step,
    copying: Copying,
    types: Vec<u32>,
    columns: Vec<Column>,
    rows: u64,
    failure: Option<Box<ServerError>>,
    has_started: bool,
    was_retried: bool,
    /// Whether it asked to keep a transaction and the server undid it.
    was_undone: bool,
}

/// A connection.
pub struct Session {
    config: Config,
    nonce: String,
    phase: Phase,
    decoder: Decoder,
    output: Vec<u8>,
    events: VecDeque<Event>,
    /// The digest of the certificate, for [`Binding::Certificate`].
    certificate: Option<Vec<u8>>,
    is_secure: bool,
    key: Option<(u32, Vec<u8>)>,
    parameters: Vec<(String, String)>,
    transaction: Transaction,
    /// Why the transaction that is open failed.
    broken: Option<Box<ServerError>>,
    queries: VecDeque<Query>,
    /// The statements that the server has, from the one that was used the longest time ago.
    statements: VecDeque<(Rc<str>, Rc<Statement>)>,
    last_id: u64,
    last_name: u64,
}

impl Session {
    /// A new connection, which has something to write already. `nonce` is a random text of letters and digits.
    #[must_use]
    pub fn new(config: Config, nonce: &str) -> Self {
        let mut session = Self {
            nonce: nonce.to_owned(),
            phase: Phase::Asking,
            decoder: Decoder::default(),
            output: Vec::new(),
            events: VecDeque::new(),
            certificate: None,
            is_secure: false,
            key: None,
            parameters: Vec::new(),
            transaction: Transaction::None,
            broken: None,
            queries: VecDeque::new(),
            statements: VecDeque::new(),
            last_id: 0,
            last_name: 0,
            config,
        };
        if session.config.tls == Tls::Off {
            session.enter();
        } else {
            session.output = tls_request();
        }
        session
    }

    /// Goes on after TLS started. `certificate` is the digest of `tls-server-end-point`, when the signature of the
    /// certificate has one.
    pub fn secured(&mut self, certificate: Option<Vec<u8>>) {
        self.is_secure = true;
        self.certificate = certificate;
        self.enter();
    }

    fn enter(&mut self) {
        self.phase = Phase::Entering(None);
        let config = &self.config;
        message(&mut self.output, None, |out| {
            out.extend_from_slice(&PROTOCOL.to_be_bytes());
            let own = [("user", Some(&config.user)), ("database", config.database.as_ref())];
            let own = own.into_iter().filter_map(|(name, value)| Some((name, value?.as_str())));
            let more = config.parameters.iter().map(|(name, value)| (name.as_str(), value.as_str()));
            for (name, value) in own.chain([("client_encoding", "UTF8")]).chain(more) {
                // A zero ends a text, so what comes after it would be another parameter.
                text(out, &name.replace('\0', ""));
                text(out, &value.replace('\0', ""));
            }
            out.push(0);
        });
    }

    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.decoder.feed(bytes);
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// The state of the transaction after the last query that ended.
    #[must_use]
    pub fn transaction(&self) -> Transaction {
        self.transaction
    }

    /// How many queries have not ended.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.queries.len()
    }

    /// What the server says of itself, such as its version in `server_version`.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&str> {
        self.parameters.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    /// The bytes that cancel the query that runs, for another connection to the same server.
    #[must_use]
    pub fn cancel_request(&self) -> Option<Vec<u8>> {
        let (process, key) = self.key.as_ref()?;
        let mut out = Vec::new();
        message(&mut out, None, |out| {
            out.extend_from_slice(&CANCEL_REQUEST.to_be_bytes());
            out.extend_from_slice(&process.to_be_bytes());
            out.extend_from_slice(key);
        });
        Some(out)
    }

    /// Says goodbye.
    pub fn close(&mut self) {
        message(&mut self.output, Some(b'X'), |_| {});
    }

    /// Runs a query with its parameters. It can go before the others end, and the answers come in order.
    pub fn query(&mut self, text: &str, parameters: Vec<Value>) -> u64 {
        self.add(Kind::Query, text, parameters)
    }

    /// Asks for the types of a query, which does not run.
    pub fn describe(&mut self, text: &str) -> u64 {
        self.add(Kind::Description, text, Vec::new())
    }

    /// Runs several statements in a text, as those of a migration.
    pub fn script(&mut self, text: &str) -> u64 {
        self.add(Kind::Script, text, Vec::new())
    }

    /// Runs a `COPY` in any direction. The queries after it wait for its end.
    pub fn start_copy(&mut self, text: &str) -> u64 {
        self.add(Kind::Copy, text, Vec::new())
    }

    fn add(&mut self, kind: Kind, text: &str, parameters: Vec<Value>) -> u64 {
        self.last_id += 1;
        self.queries.push_back(Query {
            id: self.last_id,
            kind,
            text: text.into(),
            parameters,
            step: Step::Queued,
            copying: Copying::No,
            types: Vec::new(),
            columns: Vec::new(),
            rows: 0,
            failure: None,
            has_started: false,
            was_retried: false,
            was_undone: false,
        });
        self.send();
        self.last_id
    }

    /// Sends the data of a `COPY`. It does nothing when none waits for it.
    pub fn copy(&mut self, data: &[u8]) {
        if self.queries.front().is_some_and(|query| query.copying == Copying::Open) {
            message(&mut self.output, Some(b'd'), |out| out.extend_from_slice(data));
        }
    }

    /// Ends the data of a `COPY`. With a reason the server throws away what came.
    pub fn end_copy(&mut self, reason: Option<&str>) {
        let Some(query) = self.queries.front_mut().filter(|query| query.copying == Copying::Open) else { return };
        query.copying = Copying::Ended;
        match reason {
            None => message(&mut self.output, Some(b'c'), |_| {}),
            Some(reason) => message(&mut self.output, Some(b'f'), |out| text(out, &reason.replace('\0', ""))),
        }
        self.sync();
    }

    /// The point where the server goes on after an error, and that it answers once.
    fn sync(&mut self) {
        message(&mut self.output, Some(b'S'), |_| {});
    }

    /// Sends the queries that can go now.
    fn send(&mut self) {
        if !matches!(self.phase, Phase::Open) {
            return;
        }
        let mut at = 0;
        while let Some(query) = self.queries.get(at) {
            match &query.step {
                Step::Describing(_) => return,
                Step::Executing(_) if query.kind == Kind::Copy => return,
                Step::Executing(_) => at += 1,
                Step::Queued => {
                    if !self.send_one(at) {
                        return;
                    }
                }
            }
        }
    }

    /// Sends the query in a place, or what comes before it. Says whether the next one can go.
    fn send_one(&mut self, at: usize) -> bool {
        let query = &mut self.queries[at];
        let has_zero = query.text.contains('\0');
        if query.kind == Kind::Script && !has_zero {
            query.step = Step::Executing(None);
            message(&mut self.output, Some(b'Q'), |out| text(out, &query.text));
            return true;
        }
        if let Some(place) = self.statements.iter().position(|(text, _)| *text == query.text) {
            let Some(entry) = self.statements.remove(place) else { return false };
            let statement = Rc::clone(&entry.1);
            self.statements.push_back(entry);
            return self.use_statement(at, &statement);
        }
        self.last_name += 1;
        let name = format!("s{}", self.last_name);
        // The server gives an error for a query without its end, and a zero in the text would end it before.
        let source = query.text.replace('\0', "\u{fffd}");
        message(&mut self.output, Some(b'P'), |out| {
            text(out, &name);
            text(out, &source);
            out.extend_from_slice(&[0; 2]);
        });
        message(&mut self.output, Some(b'D'), |out| {
            out.push(b'S');
            text(out, &name);
        });
        query.step = Step::Describing(name);
        self.sync();
        false
    }

    /// Runs the query in a place, or says what it is when that is all that it asks for.
    fn use_statement(&mut self, at: usize, statement: &Rc<Statement>) -> bool {
        let query = &self.queries[at];
        if query.kind != Kind::Description {
            return self.bind(at, statement);
        }
        self.events.push_back(Event::Described(query.id, Rc::clone(statement)));
        self.queries.remove(at);
        true
    }

    /// Runs the query in a place, whose statement is ready. A query that cannot go fails here.
    fn bind(&mut self, at: usize, statement: &Rc<Statement>) -> bool {
        let query = &mut self.queries[at];
        let parameters = match encode_all(&query.parameters, &statement.parameters) {
            Ok(parameters) => parameters,
            Err(failure) => {
                self.events.push_back(Event::Failed(query.id, failure));
                self.queries.remove(at);
                return true;
            }
        };
        query.step = Step::Executing(Some(Rc::clone(statement)));
        let goes_on = query.kind != Kind::Copy;
        message(&mut self.output, Some(b'B'), |out| {
            let count = |out: &mut Vec<u8>, count: usize| {
                out.extend_from_slice(&u16::try_from(count).unwrap_or(u16::MAX).to_be_bytes());
            };
            text(out, "");
            text(out, &statement.name);
            count(out, parameters.len());
            for parameter in &parameters {
                out.extend_from_slice(&[0, u8::from(parameter.is_binary)]);
            }
            count(out, parameters.len());
            for parameter in &parameters {
                value(out, parameter.bytes.as_deref());
            }
            count(out, statement.columns.len());
            for column in &statement.columns {
                out.extend_from_slice(&[0, u8::from(is_binary(column.kind))]);
            }
        });
        message(&mut self.output, Some(b'E'), |out| out.extend_from_slice(&[0; 5]));
        self.sync();
        goes_on
    }

    /// What to do next, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]. The connection is of no use then, and the queries that have not ended may have run.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Ok(Some(event));
            }
            match self.phase {
                Phase::Asking => match self.decoder.take_byte() {
                    None => return Ok(None),
                    Some(b'S') => {
                        self.phase = Phase::Securing;
                        // What comes before TLS can be of anyone on the way.
                        return if self.decoder.is_empty() { Ok(Some(Event::StartTls)) } else { Err(Error::Malformed) };
                    }
                    Some(b'N') if self.config.tls == Tls::Prefer => self.enter(),
                    Some(b'N') => return Err(Error::TlsRequired),
                    Some(_) => return Err(Error::Malformed),
                },
                Phase::Securing => return if self.decoder.is_empty() { Ok(None) } else { Err(Error::Malformed) },
                _ => match self.decoder.next_message()? {
                    None => return Ok(None),
                    Some(message) => self.take(message)?,
                },
            }
        }
    }

    fn take(&mut self, message: Message) -> Result<(), Error> {
        match message {
            // These come at any time.
            Message::Parameter(name, value) => {
                self.parameters.retain(|(known, _)| *known != name);
                self.parameters.push((name, value));
            }
            Message::Notice(notice) => self.events.push_back(Event::Notice(notice)),
            Message::Notification(channel, text) => self.events.push_back(Event::Notification(channel, text)),
            Message::Closed => {}
            Message::Error(error) if error.severity != "ERROR" || self.queries.is_empty() => {
                return Err(Error::Server(error));
            }
            Message::Auth(auth) if matches!(self.phase, Phase::Entering(_)) => self.authenticate(auth)?,
            Message::Key(process, key) if matches!(self.phase, Phase::Entered) => self.key = Some((process, key)),
            Message::Version if matches!(self.phase, Phase::Entering(_) | Phase::Entered) => {}
            Message::Ready(b'I') if matches!(self.phase, Phase::Entered) => {
                self.phase = Phase::Open;
                self.events.push_back(Event::Ready);
                self.send();
            }
            message if matches!(self.phase, Phase::Open) => self.answer(message)?,
            _ => return Err(Error::Malformed),
        }
        Ok(())
    }

    fn authenticate(&mut self, auth: Auth) -> Result<(), Error> {
        let Phase::Entering(exchange) = &mut self.phase else { return Err(Error::Malformed) };
        let password = || self.config.password.as_deref().ok_or(Error::NoPassword);
        match (auth, exchange) {
            // A server that asks for the proof and does not wait for it, or that gives none, can be any.
            (Auth::Ok, None) => self.phase = Phase::Entered,
            (Auth::Ok, Some(_)) => return Err(Error::Scram(scram::Error::Impostor)),
            (Auth::Cleartext, None) if self.is_secure => {
                let password = password()?.replace('\0', "");
                message(&mut self.output, Some(b'p'), |out| text(out, &password));
            }
            (Auth::Sasl(names), exchange @ None) => {
                let is_offered = |name: &str| names.iter().any(|known| known == name);
                let (name, binding) = match &self.certificate {
                    Some(digest) if is_offered(scram::PLUS) => (scram::PLUS, Binding::Certificate(digest)),
                    _ if !is_offered(scram::PLAIN) => return Err(Error::UnknownAuth),
                    Some(_) => (scram::PLAIN, Binding::NotOffered),
                    None => (scram::PLAIN, Binding::None),
                };
                let scram = Scram::new("", password()?, &self.nonce, binding);
                message(&mut self.output, Some(b'p'), |out| {
                    text(out, name);
                    value(out, Some(scram.first().as_bytes()));
                });
                *exchange = Some(scram);
            }
            (Auth::Continue(bytes), Some(scram)) => {
                let answer = scram.respond(std::str::from_utf8(&bytes).map_err(|_| Error::Malformed)?)?;
                message(&mut self.output, Some(b'p'), |out| out.extend_from_slice(answer.as_bytes()));
            }
            (Auth::Final(bytes), Some(scram)) => {
                scram.finish(std::str::from_utf8(&bytes).map_err(|_| Error::Malformed)?)?;
                // The `Ok` comes after this one.
                self.phase = Phase::Entering(None);
            }
            (Auth::Cleartext | Auth::Other(_), None) => return Err(Error::UnknownAuth),
            _ => return Err(Error::Malformed),
        }
        Ok(())
    }

    /// The server ended the first query, and says how the transaction is.
    fn ready(&mut self, state: u8) -> Result<(), Error> {
        self.transaction = match state {
            b'I' => Transaction::None,
            b'T' => Transaction::Open,
            b'E' => Transaction::Failed,
            _ => return Err(Error::Malformed),
        };
        let broken = self.broken.take();
        let query = self.queries.front_mut().ok_or(Error::Malformed)?;
        if query.was_undone {
            // For the server this is no error, and the program would take its rows for kept.
            query.failure = broken;
        } else if self.transaction == Transaction::Failed {
            self.broken = broken.or_else(|| query.failure.clone());
        }
        self.end()
    }

    /// The answers to the first query that has not ended.
    fn answer(&mut self, message: Message) -> Result<(), Error> {
        let query = self.queries.front_mut().ok_or(Error::Malformed)?;
        let id = query.id;
        match (&query.step, message) {
            (_, Message::Ready(state)) => return self.ready(state),
            (Step::Queued, _) => return Err(Error::Malformed),
            (_, Message::Error(error)) => {
                query.failure = Some(error);
                // The server reads no more of the data, and it waits for this one.
                if query.copying == Copying::Open {
                    query.copying = Copying::Ended;
                    self.sync();
                }
            }
            (Step::Describing(_), Message::Parameters(types)) => query.types = types,
            (Step::Describing(_), Message::Columns(columns)) => query.columns = columns,
            // The server takes the parameters once, and before any other answer.
            (Step::Executing(Some(_)), message) if query.has_started == (message == Message::Bound) => {
                return Err(Error::Malformed);
            }
            (Step::Executing(Some(statement)), Message::Bound) => {
                query.has_started = true;
                self.events.push_back(Event::Started(id, Rc::clone(statement)));
            }
            (Step::Describing(_), Message::Parsed | Message::NoData)
            | (Step::Executing(None), Message::Row(_) | Message::Columns(_))
            | (Step::Executing(_), Message::Empty) => {}
            (Step::Executing(Some(statement)), Message::Row(row)) if row.len() == statement.columns.len() => {
                self.events.push_back(Event::Row(id, row));
            }
            (Step::Executing(_), Message::Complete(tag)) => {
                let count = tag.rsplit(' ').next().and_then(|count| count.parse().ok());
                query.rows = query.rows.saturating_add(count.unwrap_or(0));
                query.was_undone = tag == "ROLLBACK" && query.text.eq_ignore_ascii_case("commit");
            }
            // Data in the middle of other queries has no way back to them, so only a `COPY` of `start_copy` takes it.
            (Step::Executing(_), Message::CopyIn) if query.kind == Kind::Copy && query.copying == Copying::No => {
                query.copying = Copying::Open;
                self.events.push_back(Event::CopyIn(id));
            }
            (Step::Executing(_), Message::CopyOut | Message::CopyDone) if query.kind == Kind::Copy => {}
            (Step::Executing(_), Message::CopyData(data)) if query.kind == Kind::Copy => {
                self.events.push_back(Event::CopyData(id, data));
            }
            _ => return Err(Error::Malformed),
        }
        Ok(())
    }

    /// The first query ended, or the server said what types it has.
    fn end(&mut self) -> Result<(), Error> {
        let mut query = self.queries.pop_front().ok_or(Error::Malformed)?;
        match (std::mem::replace(&mut query.step, Step::Queued), query.failure.take()) {
            (Step::Queued, _) => return Err(Error::Malformed),
            (Step::Executing(statement), None)
                if query.copying == Copying::Open || (statement.is_some() && !query.has_started) =>
            {
                return Err(Error::Malformed);
            }
            (Step::Executing(_), None) => self.events.push_back(Event::Done(query.id, query.rows)),
            (Step::Describing(name), None) => {
                let (parameters, columns) = (std::mem::take(&mut query.types), std::mem::take(&mut query.columns));
                let statement = Rc::new(Statement { name, parameters, columns });
                if self.statements.len() == MOST_STATEMENTS {
                    self.forget(0);
                }
                self.statements.push_back((Rc::clone(&query.text), Rc::clone(&statement)));
                self.queries.push_front(query);
                self.use_statement(0, &statement);
            }
            (step, Some(error)) => {
                if self.is_stale(&query, &step, &error) {
                    query.was_retried = true;
                    self.queries.push_front(query);
                } else {
                    self.events.push_back(Event::Failed(query.id, Failure::Server(error)));
                }
            }
        }
        self.send();
        Ok(())
    }

    /// Whether a query failed before it ran because its statement was old, and it can go again. The statement is
    /// forgotten.
    fn is_stale(&mut self, query: &Query, step: &Step, error: &ServerError) -> bool {
        let Step::Executing(Some(statement)) = step else { return false };
        let has_changed = error.code == CHANGED_STATEMENT.0 && error.routine.as_deref() == Some(CHANGED_STATEMENT.1);
        if query.has_started || !(has_changed || error.code == UNKNOWN_STATEMENT) {
            return false;
        }
        if let Some(place) = self.statements.iter().position(|(_, known)| Rc::ptr_eq(known, statement)) {
            self.forget(place);
        }
        // A query that went after it ran already, and in a transaction nothing runs after the error.
        let is_last = self.queries.iter().all(|next| next.step == Step::Queued);
        is_last && !query.was_retried && self.transaction == Transaction::None
    }

    /// Closes a statement in the server, with the next query.
    fn forget(&mut self, place: usize) {
        if let Some((_, statement)) = self.statements.remove(place) {
            message(&mut self.output, Some(b'C'), |out| {
                out.push(b'S');
                text(out, &statement.name);
            });
        }
    }
}

fn encode_all(values: &[Value], types: &[u32]) -> Result<Vec<Encoded>, Failure> {
    if values.len() != types.len() {
        return Err(Failure::Count { wanted: types.len(), given: values.len() });
    }
    let encode =
        |(at, (value, kind)): (usize, (&Value, &u32))| encode(value, *kind).map_err(|_| Failure::Parameter(at));
    values.iter().zip(types).enumerate().map(encode).collect()
}
