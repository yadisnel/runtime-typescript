//! The operations that `std/sql/` asks for (010 `contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::path::PathBuf;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, Buffer, Ended, Module};

use crate::databases::{self, Got, Next, Target};
use crate::failure::Failure;
use crate::file::File;
use crate::pool::Options;
use crate::question::{Outcome, Question};
use crate::sqlite::Config;
use crate::way;

/// The module that `rt_sql_module` gives.
pub static MODULE: Module = Module { start: way::start, now, stop: databases::stop };

/// The operations that never wait.
mod at_once {
    /// Takes the path of a file, whether it is only read, whether it is created, how many milliseconds to wait for a
    /// lock, and the names and the values of its pragmas; gives the number of the database.
    pub const OPEN_FILE: i64 = 0;
    /// Takes a database and gives [`super::Got`]: 0 and a connection, 1 to open one, or 2 and a ticket.
    pub const ACQUIRE: i64 = 1;
    /// Takes a database and a connection and gives [`super::Next`]: 0 for nobody, 1 with a ticket and its connection,
    /// or 2 with a ticket that opens one.
    pub const RELEASE: i64 = 2;
    /// Takes a database whose connection did not open, and gives the same.
    pub const DISCARD: i64 = 3;
    /// Takes a database and a ticket, and gives 1 when it waited still.
    pub const CANCEL: i64 = 4;
    /// Takes a database and gives the tickets of those who wait.
    pub const CLOSE: i64 = 5;
    /// Takes a database and gives how many connections are open and free, how many wait and how many got one.
    pub const STATS: i64 = 6;
}

/// The operations that wait. All but the first one take a connection.
mod waiting {
    /// Takes a database and gives a new connection.
    pub const CONNECT: i64 = 20;
    /// Takes the text, the fields and the values of a query, and gives how many rows it changed, whether it gave an
    /// identifier and which, how many rows it has, how many bytes they are, and the rows.
    pub const QUERY: i64 = 21;
    /// Takes a text of statements.
    pub const SCRIPT: i64 = 22;
    /// Takes the same as `QUERY` and gives a cursor, whose rows are read with the next one.
    pub const START: i64 = 23;
    /// Takes a cursor and the fields and gives the next rows as `QUERY`, which are none at the end.
    pub const NEXT: i64 = 24;
    /// Ends a cursor.
    pub const END: i64 = 25;
    /// Takes the path of a file and how many milliseconds to wait for its lock.
    pub const BACKUP: i64 = 26;
}

fn stats(database: i64) -> Result<Answer, Failure> {
    let stats = databases::stats(database)?;
    let count = |value: usize| i64::try_from(value).unwrap_or(i64::MAX);
    let acquired = i64::try_from(stats.acquired).unwrap_or(i64::MAX);
    Ok(Answer::of_numbers(vec![count(stats.open), count(stats.idle), count(stats.waiting), acquired]))
}

fn millis(given: &mut Arguments) -> Duration {
    Duration::from_millis(given.given().unwrap_or_default())
}

fn open_file(given: &mut Arguments) -> Answer {
    let path = PathBuf::from(given.text());
    let (read_only, create) = (given.flag(), given.flag());
    let busy_timeout = millis(given);
    let texts = given.texts();
    let pragmas = texts.as_chunks::<2>().0.iter().map(|[name, value]| (name.clone(), value.clone())).collect();
    let target = Target::Sqlite(path, Config { read_only, create, busy_timeout, pragmas });
    // The connection stays: a database in memory goes away with it.
    let options = Options { min: 1, max: 1, ..Options::default() };
    Answer::of_numbers(vec![databases::add(target, options)])
}

fn of_next(next: Next) -> Answer {
    Answer::of_numbers(match next {
        Next::Nobody => vec![0],
        Next::Connection(ticket, connection) => vec![1, ticket, connection],
        Next::Open(ticket) => vec![2, ticket],
    })
}

fn at_once(asked: Asked) -> Result<Answer, Failure> {
    let operation = asked.operation;
    let mut given = asked.arguments();
    if operation == at_once::OPEN_FILE {
        return Ok(open_file(&mut given));
    }
    let subject = given.number();
    Ok(match operation {
        at_once::ACQUIRE => Answer::of_numbers(match databases::acquire(subject)? {
            Got::Connection(connection) => vec![0, connection],
            Got::Open => vec![1],
            Got::Wait(ticket) => vec![2, ticket],
        }),
        at_once::RELEASE => of_next(databases::release(subject, given.number())?),
        at_once::DISCARD => of_next(databases::discard(subject)?),
        at_once::CANCEL => Answer::of_numbers(vec![databases::cancel(subject, given.number())?.into()]),
        at_once::CLOSE => Answer::of_numbers(databases::close(subject)?),
        at_once::STATS => stats(subject)?,
        _ => return Err(Failure::closed()),
    })
}

fn now(asked: Asked) -> Ended {
    at_once(asked).map_err(Answer::from)
}

fn of_outcome(outcome: Outcome) -> Answer {
    let length = i64::try_from(outcome.rows.len()).unwrap_or(i64::MAX);
    let numbers = vec![
        outcome.affected,
        outcome.last_id.is_some().into(),
        outcome.last_id.unwrap_or_default(),
        outcome.count,
        length,
    ];
    Answer { numbers, bytes: vec![Buffer::Outside(outcome.rows)], ..Answer::default() }
}

fn question(given: &mut Arguments) -> Question {
    Question { text: given.text(), fields: given.text(), values: given.data() }
}

pub(crate) async fn serve(asked: Asked) -> Ended {
    let operation = asked.operation;
    let mut given = asked.arguments();
    let subject = given.number();
    let result = if operation == waiting::CONNECT {
        connect(subject).await
    } else {
        match databases::take(subject) {
            Ok(file) => {
                let (file, result) = work(file, operation, given).await;
                databases::put_back(subject, file);
                result
            }
            Err(failure) => Err(failure),
        }
    };
    result.map_err(Answer::from)
}

async fn connect(database: i64) -> Result<Answer, Failure> {
    let Target::Sqlite(path, config) = databases::target(database)?;
    let file = File::open(path, config).await?;
    Ok(Answer::of_numbers(vec![databases::keep(file)]))
}

async fn work(file: File, operation: i64, mut given: Arguments) -> (Option<File>, Result<Answer, Failure>) {
    let nothing = |()| Answer::default();
    match operation {
        waiting::QUERY => {
            let (file, outcome) = file.query(question(&mut given)).await;
            (file, outcome.map(of_outcome))
        }
        waiting::SCRIPT => {
            let (file, done) = file.script(given.text()).await;
            (file, done.map(nothing))
        }
        waiting::START => {
            let (file, cursor) = file.start(question(&mut given)).await;
            (file, cursor.map(|cursor| Answer::of_numbers(vec![cursor])))
        }
        waiting::NEXT => {
            let (file, outcome) = file.next_rows(given.number(), given.text()).await;
            (file, outcome.map(of_outcome))
        }
        waiting::END => {
            let mut file = file;
            file.end(given.number());
            (Some(file), Ok(Answer::default()))
        }
        waiting::BACKUP => {
            let (path, wait) = (PathBuf::from(given.text()), millis(&mut given));
            let (file, done) = file.backup(path, wait).await;
            (file, done.map(nothing))
        }
        _ => (Some(file), Err(Failure::closed())),
    }
}
