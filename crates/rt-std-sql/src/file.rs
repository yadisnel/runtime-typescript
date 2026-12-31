//! The queries of a connection to SQLite. Each one works in one call that may block, and its rows are decoded
//! after it, so that the thread of the pool goes back at once.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rt_sqlite::{Connection, Statement, Value as Stored};

use crate::decode::Plan;
use crate::failure::{Failure, code};
use crate::packed;
use crate::question::{BATCH, Outcome, Question};
use crate::sqlite::{self, Config};
use crate::value::Value;
use crate::way::blocking;

/// An open database.
#[derive(Debug)]
pub(crate) struct File {
    db: Connection,
    last_cursor: i64,
    cursors: BTreeMap<i64, Cursor>,
}

/// A query whose rows are read little by little.
#[derive(Debug)]
struct Cursor {
    statement: Statement,
    columns: Vec<String>,
    /// Whether it gave its last row. SQLite would start the query again.
    has_ended: bool,
}

/// What a call to the database gives.
struct Found {
    affected: i64,
    last_id: Option<i64>,
    columns: Vec<String>,
    rows: Vec<Vec<Stored>>,
}

fn parameters(values: &[u8]) -> Result<Vec<Stored>, Failure> {
    let values = packed::values(values).map_err(|_| Failure::malformed())?;
    let stored = |(place, value): (usize, &Value)| sqlite::encode(value).map_err(|_| Failure::of_parameter(place));
    values.iter().enumerate().map(stored).collect()
}

fn of_query(query: &str) -> impl Fn(rt_sqlite::Error) -> Failure {
    move |error| Failure::of_sqlite(code::QUERY, &error, query)
}

/// The words that say what a statement does.
const STATEMENTS: [&str; 5] = ["select", "insert", "replace", "update", "delete"];

/// The word of a statement that says what it does, which comes after its comments and after the tables of `with`.
fn verb(query: &str) -> Option<&str> {
    let (mut rest, mut depth) = (query, 0);
    loop {
        rest = rest.trim_start();
        let first = rest.chars().next()?;
        let length = match first {
            '-' if rest.starts_with("--") => rest.find('\n').unwrap_or(rest.len()),
            '/' if rest.starts_with("/*") => rest[2..].find("*/").map_or(rest.len(), |end| end + 4),
            // Two quotes inside are the end of a text and the start of another one.
            '\'' | '"' | '`' => rest[1..].find(first).map_or(rest.len(), |end| end + 2),
            '[' => rest.find(']').map_or(rest.len(), |end| end + 1),
            c if c.is_alphabetic() || c == '_' => {
                let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
                if depth == 0 && STATEMENTS.iter().any(|name| rest[..end].eq_ignore_ascii_case(name)) {
                    return Some(&rest[..end]);
                }
                end
            }
            c => {
                depth += i32::from(c == '(') - i32::from(c == ')');
                c.len_utf8()
            }
        };
        rest = &rest[length..];
    }
}

/// Whether a text puts rows: SQLite does not say it, and it keeps the last `rowid` of a query before.
fn inserts(query: &str) -> bool {
    verb(query).is_some_and(|verb| ["insert", "replace"].iter().any(|name| verb.eq_ignore_ascii_case(name)))
}

/// Packs the rows of a query, whose columns have these names, in the fields that the program wants.
fn pack(fields: &str, columns: &[String], rows: &[Vec<Stored>]) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    if fields.is_empty() || columns.is_empty() {
        return Ok(out);
    }
    let fields = packed::fields(fields).map_err(|_| Failure::malformed())?;
    let names: Vec<&str> = columns.iter().map(String::as_str).collect();
    let plan = Plan::new(fields, &names)?;
    for row in rows {
        sqlite::decode(&plan, row)?.iter().for_each(|value| packed::put(value, &mut out));
    }
    Ok(out)
}

impl File {
    pub(crate) async fn open(path: PathBuf, config: Config) -> Result<Self, Failure> {
        blocking(move || {
            let opened = sqlite::open(&path, &config);
            let db = opened.map_err(|error| Failure::of_sqlite(code::CONNECTION, &error, ""))?;
            Ok(Self { db, last_cursor: 0, cursors: BTreeMap::new() })
        })
        .await
    }

    /// Runs `call` with the database, which comes back also when it fails.
    async fn with<T: Send + 'static>(
        self,
        call: impl FnOnce(&mut Self) -> Result<T, Failure> + Send + 'static,
    ) -> (Option<Self>, Result<T, Failure>) {
        // A call that the pool refuses does not run, and the database is still here.
        let slot = Arc::new(Mutex::new(Some(self)));
        let inside = Arc::clone(&slot);
        let take = |slot: &Mutex<Option<Self>>| slot.lock().unwrap_or_else(PoisonError::into_inner).take();
        let done = blocking(move || {
            let mut file = take(&inside).ok_or_else(Failure::closed)?;
            let result = call(&mut file);
            Ok((file, result))
        });
        match done.await {
            Ok((file, result)) => (Some(file), result),
            Err(failure) => (take(&slot), Err(failure)),
        }
    }

    pub(crate) async fn query(self, question: Question) -> (Option<Self>, Result<Outcome, Failure>) {
        let Question { text, values, fields } = question;
        let given = match parameters(&values) {
            Ok(given) => given,
            Err(failure) => return (Some(self), Err(failure)),
        };
        let (file, found) = self.with(move |file| file.run(&text, &given)).await;
        let outcome = found.and_then(|found| {
            let rows = pack(&fields, &found.columns, &found.rows)?;
            let count = i64::try_from(found.rows.len()).unwrap_or(i64::MAX);
            Ok(Outcome { affected: found.affected, last_id: found.last_id, count, rows })
        });
        (file, outcome)
    }

    fn run(&mut self, text: &str, given: &[Stored]) -> Result<Found, Failure> {
        let fail = of_query(text);
        let before = self.db.total_changes();
        let mut statement = self.db.prepare(text).map_err(&fail)?;
        self.db.bind(&mut statement, given).map_err(&fail)?;
        let mut rows = Vec::new();
        while let Some(row) = self.db.next_row(&mut statement).map_err(&fail)? {
            rows.push(row);
        }
        let columns = statement.columns().into_iter().map(|column| column.name).collect();
        self.db.finish(statement);
        let affected = if self.db.total_changes() == before { 0 } else { self.db.changes() };
        let last_id = (affected > 0 && inserts(text)).then(|| self.db.last_insert_id());
        Ok(Found { affected, last_id, columns, rows })
    }

    /// Runs the statements of a text.
    pub(crate) async fn script(self, text: String) -> (Option<Self>, Result<(), Failure>) {
        self.with(move |file| file.db.script(&text).map_err(of_query(&text))).await
    }

    /// Starts a query and gives its cursor, whose rows [`File::next_rows`] gives.
    pub(crate) async fn start(self, question: Question) -> (Option<Self>, Result<i64, Failure>) {
        let Question { text, values, .. } = question;
        self.with(move |file| {
            let fail = of_query(&text);
            let given = parameters(&values)?;
            let mut statement = file.db.prepare(&text).map_err(&fail)?;
            file.db.bind(&mut statement, &given).map_err(&fail)?;
            let columns = statement.columns().into_iter().map(|column| column.name).collect();
            file.last_cursor += 1;
            file.cursors.insert(file.last_cursor, Cursor { statement, columns, has_ended: false });
            Ok(file.last_cursor)
        })
        .await
    }

    /// The next rows of a cursor, which are none at its end.
    pub(crate) async fn next_rows(self, cursor: i64, fields: String) -> (Option<Self>, Result<Outcome, Failure>) {
        let (file, found) = self
            .with(move |file| {
                let Self { db, cursors, .. } = file;
                let cursor = cursors.get_mut(&cursor).ok_or_else(Failure::closed)?;
                let mut rows = Vec::new();
                while rows.len() < BATCH && !cursor.has_ended {
                    let row = db.next_row(&mut cursor.statement).map_err(of_query(""))?;
                    cursor.has_ended = row.is_none();
                    rows.extend(row);
                }
                Ok((cursor.columns.clone(), rows))
            })
            .await;
        let outcome = found.and_then(|(columns, rows)| {
            let count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
            Ok(Outcome { count, rows: pack(&fields, &columns, &rows)?, ..Outcome::default() })
        });
        (file, outcome)
    }

    /// Whether the next one who uses it finds no transaction open.
    pub(crate) fn is_idle(&self) -> bool {
        !self.db.is_in_transaction()
    }

    /// Ends the query of [`File::start`].
    pub(crate) fn end(&mut self, cursor: i64) {
        if let Some(cursor) = self.cursors.remove(&cursor) {
            self.db.finish(cursor.statement);
        }
    }

    /// Ends every query of [`File::start`].
    pub(crate) fn end_all(&mut self) {
        for cursor in std::mem::take(&mut self.cursors).into_values() {
            self.db.finish(cursor.statement);
        }
    }

    pub(crate) async fn backup(self, to: PathBuf, busy_timeout: Duration) -> (Option<Self>, Result<(), Failure>) {
        let fail = |error| Failure::of_sqlite(code::QUERY, &error, "");
        self.with(move |file| file.db.backup(&to, busy_timeout).map_err(fail)).await
    }
}
