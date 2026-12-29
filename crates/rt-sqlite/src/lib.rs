//! SQLite, built from its amalgamation, and a safe connection to it.
//!
//! Every call can wait for the disk, so a program of rt makes them on its blocking pool.
#![deny(unsafe_code)]

mod ffi;

use std::collections::VecDeque;
use std::ffi::CString;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use ffi::{Database, Prepared};

/// How many statements a connection keeps ready.
const MOST_STATEMENTS: usize = 256;

/// A value of SQLite.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `NULL`
    Null,
    /// `integer`
    Integer(i64),
    /// `real`
    Real(f64),
    /// `text`
    Text(String),
    /// `blob`, or a text that is not UTF-8.
    Blob(Vec<u8>),
}

/// An error of SQLite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The extended code.
    pub code: i32,
    /// The text for a person.
    pub message: String,
    /// The byte of the query where it is.
    pub offset: Option<usize>,
}

impl Error {
    fn of(code: i32) -> Self {
        Self { code, message: ffi::describe(code), offset: None }
    }

    fn misuse(message: &str) -> Self {
        Self { code: ffi::MISUSE, message: message.to_owned(), offset: None }
    }

    /// The code without its extension, as `SQLITE_BUSY` (5) or `SQLITE_CONSTRAINT` (19).
    #[must_use]
    pub fn primary(&self) -> i32 {
        self.code & 0xFF
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for Error {}

/// How a database opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Whether nothing can change.
    pub read_only: bool,
    /// Whether a file that does not exist is created.
    pub create: bool,
    /// How long a statement waits for the lock of another connection.
    pub busy_timeout: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self { read_only: false, create: true, busy_timeout: Duration::from_secs(5) }
    }
}

/// A column of a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// The type that its table declares, or `None` for an expression.
    pub kind: Option<String>,
    /// The table that it comes from, or `None` for an expression.
    pub table: Option<String>,
    /// Its name in that table.
    pub origin: Option<String>,
}

/// A statement that is ready, taken from its connection until [`Connection::finish`].
#[derive(Debug)]
pub struct Statement {
    sql: String,
    prepared: Prepared,
}

impl Statement {
    /// How many parameters it has.
    #[must_use]
    pub fn parameters(&self) -> usize {
        self.prepared.parameters()
    }

    /// Its columns, which are none for a statement that gives no rows.
    #[must_use]
    pub fn columns(&self) -> Vec<Column> {
        let column = |at| {
            let [name, kind, table, origin] = self.prepared.column(at);
            Column { name: name.unwrap_or_default(), kind, table, origin }
        };
        (0..self.prepared.width()).map(column).collect()
    }
}

/// A connection to a database.
#[derive(Debug)]
pub struct Connection {
    db: Database,
    /// The statements that nobody uses, from the one that came back the longest time ago.
    statements: VecDeque<Statement>,
}

impl Connection {
    /// Opens a file, or a database in memory for `:memory:`.
    ///
    /// # Errors
    ///
    /// Any error of SQLite, and a path with a zero.
    pub fn open(path: &Path, options: Options) -> Result<Self, Error> {
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| Error::misuse("the path has a zero"))?;
        let access = match options {
            Options { read_only: true, .. } => ffi::OPEN_READONLY,
            Options { create: true, .. } => ffi::OPEN_READWRITE | ffi::OPEN_CREATE,
            _ => ffi::OPEN_READWRITE,
        };
        let db = Database::open(&path, access)?;
        db.set_busy_timeout(i32::try_from(options.busy_timeout.as_millis()).unwrap_or(i32::MAX))?;
        Ok(Self { db, statements: VecDeque::new() })
    }

    /// Prepares a statement, or takes it from those that are ready.
    ///
    /// # Errors
    ///
    /// Any error of SQLite, and a text that is not one statement.
    pub fn prepare(&mut self, sql: &str) -> Result<Statement, Error> {
        let known = self.statements.iter().position(|statement| statement.sql == sql);
        if let Some(statement) = known.and_then(|place| self.statements.remove(place)) {
            return Ok(statement);
        }
        let (prepared, end) = self.compile(sql)?;
        let prepared = prepared.ok_or_else(|| Error::misuse("the query is empty"))?;
        if self.compile(&sql[end..])?.0.is_some() {
            return Err(Error::misuse("the query has several statements"));
        }
        Ok(Statement { sql: sql.to_owned(), prepared })
    }

    fn compile(&self, sql: &str) -> Result<(Option<Prepared>, usize), Error> {
        // The library would stop there without an error.
        if sql.contains('\0') {
            return Err(Error::misuse("the query has a zero"));
        }
        self.db.prepare(sql)
    }

    /// Gives the parameters of a statement, which starts from its first row.
    ///
    /// # Errors
    ///
    /// Another number of parameters, a value that is too long, and a statement of another connection.
    pub fn bind(&self, statement: &mut Statement, parameters: &[Value]) -> Result<(), Error> {
        self.own(statement)?;
        statement.prepared.reset();
        let wanted = statement.parameters();
        if wanted != parameters.len() {
            let given = parameters.len();
            return Err(Error::misuse(&format!("the query has {wanted} parameters, and {given} were given")));
        }
        (1..).zip(parameters).try_for_each(|(at, value)| self.db.check(statement.prepared.bind(at, value)))
    }

    fn own(&self, statement: &Statement) -> Result<(), Error> {
        let is_own = statement.prepared.is_of(&self.db);
        if is_own { Ok(()) } else { Err(Error::misuse("the statement is of another connection")) }
    }

    /// The next row, or `None` after the last one. The statement runs until its first row the first time.
    ///
    /// # Errors
    ///
    /// Any error of SQLite, and a statement of another connection.
    pub fn next_row(&self, statement: &mut Statement) -> Result<Option<Vec<Value>>, Error> {
        self.own(statement)?;
        statement.prepared.step().map_err(|_| self.db.error())
    }

    /// Gives a statement back, so that the next [`Connection::prepare`] of its text is fast.
    pub fn finish(&mut self, mut statement: Statement) {
        statement.prepared.reset();
        if self.own(&statement).is_err() {
            return;
        }
        if self.statements.len() == MOST_STATEMENTS {
            self.statements.pop_front();
        }
        self.statements.push_back(statement);
    }

    /// Runs a statement to its end and gives its rows.
    ///
    /// # Errors
    ///
    /// Those of [`Connection::prepare`], [`Connection::bind`] and [`Connection::next_row`].
    pub fn query(&mut self, sql: &str, parameters: &[Value]) -> Result<Vec<Vec<Value>>, Error> {
        let mut statement = self.prepare(sql)?;
        let mut rows = Vec::new();
        self.bind(&mut statement, parameters)?;
        while let Some(row) = self.next_row(&mut statement)? {
            rows.push(row);
        }
        self.finish(statement);
        Ok(rows)
    }

    /// Runs every statement of a text, as that of a migration. Nobody reads their rows.
    ///
    /// # Errors
    ///
    /// Any error of SQLite. The statements before it ran.
    pub fn script(&mut self, sql: &str) -> Result<(), Error> {
        let mut start = 0;
        while start < sql.len() {
            let whole = |error: Error| Error { offset: error.offset.map(|offset| offset + start), ..error };
            let (prepared, end) = self.compile(&sql[start..]).map_err(whole)?;
            let Some(mut prepared) = prepared else { break };
            while prepared.step().map_err(|_| self.db.error())?.is_some() {}
            start += end;
        }
        Ok(())
    }

    /// The rows that the last `insert`, `update` or `delete` changed.
    #[must_use]
    pub fn changes(&self) -> i64 {
        self.db.changes().0
    }

    /// The rows that changed since the connection opened, with those of the triggers. A statement that changes none leaves
    /// [`Connection::changes`] as it was, and this number says so.
    #[must_use]
    pub fn total_changes(&self) -> i64 {
        self.db.changes().1
    }

    /// The `rowid` of the last row that this connection inserted, or 0.
    #[must_use]
    pub fn last_insert_id(&self) -> i64 {
        self.db.last_insert_id()
    }

    /// Whether a transaction is open.
    #[must_use]
    pub fn is_in_transaction(&self) -> bool {
        self.db.is_in_transaction()
    }

    /// Copies the database into a file, whose content it replaces, while other connections use it. It waits for the
    /// lock of the file as [`Options::busy_timeout`] says.
    ///
    /// # Errors
    ///
    /// Any error of SQLite. The file has its old content then.
    pub fn backup(&self, to: &Path, busy_timeout: Duration) -> Result<(), Error> {
        let to = Self::open(to, Options { busy_timeout, ..Options::default() })?;
        self.db.copy_into(&to.db)
    }
}
