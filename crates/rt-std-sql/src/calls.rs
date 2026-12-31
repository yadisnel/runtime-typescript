//! The operations that `std/sql/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::path::PathBuf;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Buffer, Ended, Module};
use rt_std_net::{ClientOptions, client_options};

use crate::address::{Address, Kind};
use crate::databases::{self, Got, Next, Target};
use crate::failure::{Failure, code};
use crate::file::File;
use crate::held::Held;
use crate::network::Remote;
use crate::pool::Options;
use crate::postgres::session::Tls;
use crate::postgres_calls;
use crate::question::{Outcome, Question};
use crate::sqlite::Config;
use crate::way;

/// The module that `rt_sql_module` gives.
pub static MODULE: Module = Module { start: way::start, now, stop: databases::stop, at_end };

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
    /// Takes which server it is, the pool as [`super::pool_options`] reads it, how many milliseconds a connection and a
    /// statement may take, or -1 for what is not said, and TLS as [`super::set_tls`] does; the address and the name of
    /// the program. Gives the number of the database.
    pub const OPEN_SERVER: i64 = 7;
}

/// The operations that wait. All but the first one take a connection. Those from 27 to 32 are of `postgres_calls`.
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
    /// Closes a connection that is of no pool.
    pub const LEAVE: i64 = 33;
    /// Takes nothing, and waits until the program cancels it: that of who has a ticket.
    pub const WAIT: i64 = 34;
}

/// A database of SQLite is one connection, which works off the core and cannot stop in the middle.
fn at_end(asked: &Asked) -> AtEnd {
    let subject = asked.numbers.first().copied().unwrap_or_default();
    let is_file = match asked.operation {
        waiting::END | waiting::LEAVE => return AtEnd::Closes,
        waiting::WAIT => false,
        waiting::CONNECT => databases::is_file(subject),
        _ => databases::has_file(subject),
    };
    if is_file { AtEnd::Finishes } else { AtEnd::Follows }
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

/// Reads how many connections the pool keeps and has at most, and how many milliseconds a free one waits. Each one is -1
/// when nothing says it.
fn pool_options(given: &mut Arguments) -> Options {
    let usual = Options::default();
    Options {
        min: given.given().unwrap_or(usual.min),
        max: given.given().unwrap_or(usual.max).max(1),
        idle_timeout: given.given().map_or(usual.idle_timeout, Duration::from_millis),
    }
}

/// Reads 0 for what the address says, 1 for no TLS, 2 to refuse a server without it, and 3 for the same with the options
/// of `client_options`.
fn set_tls(address: &mut Address, given: &mut Arguments) -> ClientOptions {
    let kind = given.number();
    match kind {
        1 => address.tls = Some(Tls::Off),
        2 | 3 => address.tls = Some(Tls::Require),
        _ => {}
    }
    if kind == 3 { client_options(given) } else { ClientOptions::default() }
}

fn open_server(given: &mut Arguments) -> Result<Answer, Failure> {
    let (kind, name) = if given.number() == 0 { (Kind::Postgres, "PostgreSQL") } else { (Kind::MySql, "MySQL") };
    let mut address = Address::parse(&given.text())?;
    if address.kind != kind {
        return Err(Failure::new(code::DATABASE, format!("the address is not one of {name}")));
    }
    let application = given.text();
    let options = pool_options(given);
    if let Some(wait) = given.given() {
        address.connect_timeout = Some(Duration::from_millis(wait));
    }
    let parameters = [
        ("application_name", Some(application).filter(|name| !name.is_empty())),
        ("statement_timeout", given.given::<u64>().map(|wait| wait.to_string())),
    ];
    for (name, value) in parameters {
        let Some(value) = value else { continue };
        address.parameters.retain(|(known, _)| known != name);
        address.parameters.push((name.to_owned(), value));
    }
    let tls = set_tls(&mut address, given);
    let target = Target::Server(Box::new(Remote { address, tls }));
    Ok(Answer::of_numbers(vec![databases::add(target, options)]))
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
    if operation == at_once::OPEN_SERVER {
        return open_server(&mut given);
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

pub(crate) fn of_outcome(outcome: Outcome) -> Answer {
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

/// Whether a call is the wait for a connection.
pub(crate) fn is_wait(asked: &Asked) -> bool {
    asked.operation == waiting::WAIT
}

/// Runs an operation that waits.
///
/// # Errors
///
/// The place in the query; the code, the message and what else the database says.
pub async fn serve(asked: Asked) -> Ended {
    let operation = asked.operation;
    if operation == waiting::WAIT {
        return std::future::pending().await;
    }
    let mut given = asked.arguments();
    let subject = given.number();
    let result = if operation == waiting::CONNECT {
        connect(subject).await
    } else {
        match databases::take(subject) {
            Ok((held, was_free)) => {
                let held = if was_free { held.awake().await } else { Ok(held) };
                let (mut held, result) = match held {
                    Ok(held) => work(held, operation, given).await,
                    Err(failure) => (None, Err(failure)),
                };
                if let Some(held) = &mut held {
                    held.rest().await;
                }
                databases::put_back(subject, held);
                result
            }
            Err(failure) => Err(failure),
        }
    };
    result.map_err(Answer::from)
}

async fn connect(database: i64) -> Result<Answer, Failure> {
    let held = match databases::target(database)? {
        Target::Sqlite(path, config) => Held::File(File::open(path, config).await?),
        // The state of a handshake is large.
        Target::Server(remote) => Held::from(Box::pin(remote.connect()).await?),
    };
    Ok(Answer::of_numbers(vec![databases::keep(held)]))
}

async fn work(held: Held, operation: i64, mut given: Arguments) -> (Option<Held>, Result<Answer, Failure>) {
    let nothing = |()| Answer::default();
    match operation {
        waiting::QUERY => {
            let (held, outcome) = held.query(question(&mut given)).await;
            (held, outcome.map(of_outcome))
        }
        waiting::SCRIPT => {
            let (held, done) = held.script(given.text()).await;
            (held, done.map(nothing))
        }
        waiting::START => {
            let (held, cursor) = held.start(question(&mut given)).await;
            (held, cursor.map(|cursor| Answer::of_numbers(vec![cursor])))
        }
        waiting::NEXT => {
            let (held, outcome) = held.next_rows(given.number(), given.text()).await;
            (held, outcome.map(of_outcome))
        }
        waiting::END => {
            let mut held = held;
            held.end(given.number());
            (Some(held), Ok(Answer::default()))
        }
        waiting::BACKUP => {
            let (path, wait) = (PathBuf::from(given.text()), millis(&mut given));
            let (held, done) = held.backup(path, wait).await;
            (held, done.map(nothing))
        }
        waiting::LEAVE => (None, Ok(Answer::default())),
        _ => postgres_calls::work(held, operation, given).await,
    }
}
