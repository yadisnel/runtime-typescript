//! What a connection to PostgreSQL and one to MySQL have in common for [`crate::server`].

use std::rc::Rc;

use crate::failure::{Failure, code};
use crate::row::Row;
use crate::value::{Mismatch, Value};
use crate::{mysql, postgres};

/// The session of a server.
pub enum Session {
    /// Of PostgreSQL.
    Postgres(Box<postgres::session::Session>),
    /// Of MySQL or MariaDB.
    MySql(Box<mysql::session::Session>),
}

/// The columns of a result.
#[derive(Clone)]
pub(crate) enum Columns {
    Postgres(Rc<postgres::session::Statement>),
    MySql(Rc<[mysql::wire::Column]>),
}

/// What a query takes and gives.
#[derive(Clone, Debug)]
pub enum Description {
    /// Of PostgreSQL.
    Postgres(Rc<postgres::session::Statement>),
    /// Of MySQL: how many parameters it takes, and its columns.
    MySql(usize, Vec<mysql::wire::Column>),
}

/// What happened. The number is that of the query.
pub(crate) enum Happened {
    StartTls,
    Ready,
    Described(u64, Description),
    Columns(u64, Columns),
    Row(u64, Row),
    /// How many rows it read or changed, and the identifier of the first new one.
    Done(u64, u64, Option<u64>),
    Failed(u64, Failure),
    /// A `COPY` waits for its data.
    CopyIn(u64),
    CopyData(u64, Vec<u8>),
    /// A notification: its channel and its text.
    Notified(String, String),
    /// Something that the program does not see.
    Nothing,
}

impl Columns {
    pub(crate) fn names(&self) -> Vec<&str> {
        match self {
            Self::Postgres(statement) => statement.columns.iter().map(|column| column.name.as_str()).collect(),
            Self::MySql(columns) => columns.iter().map(|column| column.name.as_str()).collect(),
        }
    }

    /// The types of the columns of PostgreSQL.
    pub(crate) fn kinds(&self) -> Vec<u32> {
        match self {
            Self::Postgres(statement) => statement.columns.iter().map(|column| column.kind).collect(),
            Self::MySql(_) => Vec::new(),
        }
    }

    /// The value of `row` in the column `at`.
    pub(crate) fn value(&self, row: &Row, at: usize) -> Result<Value, Mismatch> {
        match self {
            Self::Postgres(statement) => {
                postgres::types::decode(row.get(at), statement.columns.get(at).ok_or(Mismatch)?.kind)
            }
            Self::MySql(columns) => mysql::types::decode(row.get(at), columns.get(at).ok_or(Mismatch)?),
        }
    }
}

fn of_postgres(error: &postgres::wire::ServerError) -> Failure {
    Failure {
        code: code::QUERY,
        message: error.message.clone(),
        sql_state: error.code.clone(),
        constraint: error.constraint.clone().unwrap_or_default(),
        detail: error.detail.clone().unwrap_or_default(),
        position: error.position.unwrap_or_default().into(),
    }
}

fn of_mysql(error: &mysql::wire::ServerError) -> Failure {
    Failure { sql_state: error.code.clone(), ..Failure::new(code::QUERY, error.message.clone()) }
}

fn postgres_failure(failure: &postgres::session::Failure) -> Failure {
    match failure {
        postgres::session::Failure::Server(error) => of_postgres(error),
        other => Failure::new(code::PARAMETER, other.to_string()),
    }
}

fn mysql_failure(failure: &mysql::session::Failure) -> Failure {
    match failure {
        mysql::session::Failure::Server(error) => of_mysql(error),
        other => Failure::new(code::PARAMETER, other.to_string()),
    }
}

/// What stops the query of a connection, for another connection to the same server.
pub(crate) enum Halt {
    /// All that a connection to PostgreSQL says.
    Request(Vec<u8>),
    /// A query for MySQL.
    Query(String),
}

/// The failure of a connection that is of no use any more.
fn lost(failure: Failure) -> Failure {
    Failure { code: code::CONNECTION, ..failure }
}

impl Session {
    pub(crate) fn feed(&mut self, bytes: &[u8]) {
        match self {
            Self::Postgres(session) => session.feed(bytes),
            Self::MySql(session) => session.feed(bytes),
        }
    }

    pub(crate) fn take_output(&mut self) -> Vec<u8> {
        match self {
            Self::Postgres(session) => session.take_output(),
            Self::MySql(session) => session.take_output(),
        }
    }

    /// Goes on after TLS started, with the digest of the certificate of the server.
    pub(crate) fn secured(&mut self, certificate: Option<Vec<u8>>) {
        match self {
            Self::Postgres(session) => session.secured(certificate),
            Self::MySql(session) => session.secured(),
        }
    }

    pub(crate) fn query(&mut self, text: &str, values: Vec<Value>) -> u64 {
        match self {
            Self::Postgres(session) => session.query(text, values),
            Self::MySql(session) => session.query(text, values),
        }
    }

    pub(crate) fn describe(&mut self, text: &str) -> u64 {
        match self {
            Self::Postgres(session) => session.describe(text),
            Self::MySql(session) => session.describe(text),
        }
    }

    pub(crate) fn script(&mut self, text: &str) -> u64 {
        match self {
            Self::Postgres(session) => session.script(text),
            Self::MySql(session) => session.script(text),
        }
    }

    /// The session of PostgreSQL, for what only it has.
    pub(crate) fn as_postgres(&mut self) -> Result<&mut postgres::session::Session, Failure> {
        match self {
            Self::Postgres(session) => Ok(session),
            Self::MySql(_) => Err(Failure::new(code::QUERY, "only PostgreSQL has COPY and LISTEN")),
        }
    }

    pub(crate) fn close(&mut self) {
        match self {
            Self::Postgres(session) => session.close(),
            Self::MySql(session) => session.close(),
        }
    }

    /// How to stop what the connection runs from another one, when it runs something.
    pub(crate) fn halt(&self) -> Option<Halt> {
        match self {
            Self::Postgres(session) if session.pending() > 0 => session.cancel_request().map(Halt::Request),
            Self::MySql(session) if session.pending() > 0 => Some(Halt::Query(session.cancel_query())),
            _ => None,
        }
    }

    /// Whether another one can use the connection: it runs nothing and has no transaction.
    pub(crate) fn is_idle(&self) -> bool {
        match self {
            Self::Postgres(session) => {
                session.pending() == 0 && session.transaction() == postgres::session::Transaction::None
            }
            Self::MySql(session) => session.pending() == 0 && !session.is_in_transaction(),
        }
    }

    /// What happened next with the bytes that came, or nothing when more are needed.
    pub(crate) fn next(&mut self) -> Result<Option<Happened>, Failure> {
        match self {
            Self::Postgres(session) => match session.next_event() {
                Ok(event) => Ok(event.map(from_postgres)),
                Err(postgres::session::Error::Server(error)) => Err(lost(of_postgres(&error))),
                Err(error) => Err(Failure::new(code::CONNECTION, error.to_string())),
            },
            Self::MySql(session) => match session.next_event() {
                Ok(event) => Ok(event.map(from_mysql)),
                Err(mysql::session::Error::Server(error)) => Err(lost(of_mysql(&error))),
                Err(error) => Err(Failure::new(code::CONNECTION, error.to_string())),
            },
        }
    }
}

fn from_postgres(event: postgres::session::Event) -> Happened {
    use postgres::session::Event;
    match event {
        Event::StartTls => Happened::StartTls,
        Event::Ready => Happened::Ready,
        Event::Described(id, statement) => Happened::Described(id, Description::Postgres(statement)),
        Event::Started(id, statement) => Happened::Columns(id, Columns::Postgres(statement)),
        Event::Row(id, row) => Happened::Row(id, row),
        Event::CopyIn(id) => Happened::CopyIn(id),
        Event::CopyData(id, data) => Happened::CopyData(id, data),
        Event::Done(id, rows) => Happened::Done(id, rows, None),
        Event::Failed(id, failure) => Happened::Failed(id, postgres_failure(&failure)),
        Event::Notification(channel, text) => Happened::Notified(channel, text),
        Event::Notice(_) => Happened::Nothing,
    }
}

fn from_mysql(event: mysql::session::Event) -> Happened {
    use mysql::session::Event;
    match event {
        Event::StartTls => Happened::StartTls,
        Event::Ready => Happened::Ready,
        Event::Described(id, parameters, columns) => Happened::Described(id, Description::MySql(parameters, columns)),
        Event::Started(id, columns) => Happened::Columns(id, Columns::MySql(columns)),
        Event::Row(id, row) => Happened::Row(id, row),
        Event::Done { id, rows, last_id } => Happened::Done(id, rows, last_id),
        Event::Failed(id, failure) => Happened::Failed(id, mysql_failure(&failure)),
    }
}
