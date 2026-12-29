//! The operations that `std/redis/` asks for (010 `contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use rt_abi::calls::{Answer, Arguments, Asked, Buffer, Ended, Module, Table};
use rt_std_net::{ClientOptions, Staples};

use crate::answer::put;
use crate::client::{Alone, Client, Options, Place, Servers, committed, in_transaction};
use crate::cluster::Node;
use crate::connection::Command;
use crate::error::Error;
use crate::resp3::Value;

/// The module that `rt_redis_module` gives.
pub static MODULE: Module = Module { start, now, stop };

/// An operation; its number is its place. The comments say what each one takes and what it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes a client, a held connection or 0, whether the texts of the reply are bytes, how the commands go (0 for one, 1
    /// for several, 2 for a transaction and 3 for a script), and the commands, as [`commands`] reads them. Gives the reply of one, or an
    /// array with those of all, as [`crate::answer`] writes them; null for a transaction that did not run.
    Run,
    /// Takes a client and the keys, and gives the number of a connection that watches them.
    Hold,
    /// Takes a client, whether the names are patterns, and the names. Gives the number of the subscriber.
    Subscribe,
    /// Takes a client and a subscriber. Gives 1, and the channel, the pattern or an empty text, and the message; or 0 when
    /// the subscription has ended.
    Next,
    /// Takes the options, as [`options`] reads them, and gives the number of a client. This operation and the next ones
    /// never wait.
    New,
    /// Takes a client and a subscriber, which ends.
    Unsubscribe,
    /// Takes a held connection, and closes it.
    Release,
    /// Takes a client, and closes it.
    Close,
}

impl Operation {
    const ALL: [Self; 8] =
        [Self::Run, Self::Hold, Self::Subscribe, Self::Next, Self::New, Self::Unsubscribe, Self::Release, Self::Close];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

#[derive(Default)]
struct Open {
    clients: Table<Rc<Client>>,
    held: Table<Rc<Alone>>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

type Given = Result<Answer, Error>;

/// The message, the code and what the server said, if anything.
fn failed(error: &Error) -> Answer {
    let said = if let Error::Server(error) = error { error.message.clone() } else { String::new() };
    Answer::of_texts(vec![error.to_string(), error.code().to_owned(), said])
}

fn start(asked: Asked) {
    #[cfg(target_os = "linux")]
    if rt_engine::engine::core::reactor::engine_is_ready() {
        return rt_runtime::calls::run(asked.id, serve(asked));
    }
    rt_abi::calls::finish_now(asked.id, serve(asked));
}

fn stop() {
    let Open { clients, held } = OPEN.take();
    clients.into_values().for_each(|client| client.close());
    held.into_values().for_each(|held| held.close());
}

/// Runs the operation that a call asks for.
///
/// # Errors
///
/// The message and the code of the error, and what the server said.
pub async fn serve(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::Run) => run(&mut given).await,
        Some(Operation::Hold) => hold(&mut given).await,
        Some(Operation::Subscribe) => subscribe(&mut given).await,
        Some(Operation::Next) => next(&mut given).await,
        _ => Err(Error::Closed),
    };
    answer.map_err(|error| failed(&error))
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// The message and the code of the error.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::New) => {
            let client = Rc::new(Client::new(options(&mut given)));
            Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.clients.add(client))]))
        }
        Some(Operation::Unsubscribe) => client(&mut given).map(|client| {
            client.unsubscribe(given.number());
            Answer::default()
        }),
        Some(Operation::Release) => {
            let held = OPEN.with_borrow_mut(|open| open.held.take(given.number()));
            held.inspect(|held| held.close());
            Ok(Answer::default())
        }
        // Closing twice does nothing.
        Some(Operation::Close) => {
            let client = OPEN.with_borrow_mut(|open| open.clients.take(given.number()));
            client.inspect(|client| client.close());
            Ok(Answer::default())
        }
        _ => Err(Error::Closed),
    };
    answer.map_err(|error| failed(&error))
}

fn client(given: &mut Arguments) -> Result<Rc<Client>, Error> {
    let id = given.number();
    OPEN.with_borrow(|open| open.clients.get(id).cloned()).ok_or(Error::Closed)
}

/// Reads how many servers there are and the host and the port of each one.
fn nodes(given: &mut Arguments) -> Vec<Node> {
    (0..given.number()).map(|_| Node { host: given.text(), port: given.given().unwrap_or_default() }).collect()
}

/// Reads a text after whether there is one.
fn optional(given: &mut Arguments) -> Option<String> {
    given.flag().then(|| given.text())
}

/// Reads what the servers are (0 for one, 1 for a socket of this machine, 2 for a cluster and 3 for Sentinel), the path or
/// the name of the master, and the servers; the user, the password, the database and the most connections; and whether
/// there is TLS, with `ca`, `cert`, `key` and `crl`, whether only 1.3 is taken and any certificate is, and the staples.
fn options(given: &mut Arguments) -> Options {
    let (kind, name) = (given.number(), given.text());
    let mut nodes = nodes(given);
    let first = nodes.first().cloned().unwrap_or(Node { host: String::new(), port: 0 });
    let servers = match kind {
        1 => Servers::One(Place::Unix(PathBuf::from(name))),
        2 => Servers::Cluster(first),
        3 => Servers::Sentinel(name, std::mem::take(&mut nodes)),
        _ => Servers::One(Place::Tcp(first)),
    };
    let (username, password) = (optional(given), optional(given));
    let (database, pool) = (given.given().unwrap_or_default(), given.given().unwrap_or(1));
    let tls = given.flag().then(|| ClientOptions {
        ca: given.text(),
        cert: given.text(),
        key: given.text(),
        crl: given.text(),
        only_13: given.flag(),
        is_insecure: given.flag(),
        ocsp: match given.number() {
            1 => Staples::Required,
            2 => Staples::Off,
            _ => Staples::Stapled,
        },
        ..ClientOptions::default()
    });
    Options { servers, tls, username, password, database, pool }
}

/// Reads how many commands there are; and for each one how many arguments, and whether each one is bytes and not a text.
fn commands(given: &mut Arguments) -> Vec<Command> {
    let argument = |given: &mut Arguments| if given.flag() { given.data() } else { given.text().into_bytes() };
    (0..given.number()).map(|_| (0..given.number()).map(|_| argument(given)).collect()).collect()
}

async fn run(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let (held, as_bytes, how) = (given.number(), given.flag(), given.number());
    let commands = commands(given);
    let held = match held {
        0 => None,
        id => Some(OPEN.with_borrow(|open| open.held.get(id).cloned()).ok_or(Error::Closed)?),
    };
    let value = match (how, held) {
        (2, None) => client.transaction(commands).await?.map_or(Value::Null, Value::Array),
        (2, Some(held)) => committed(held.run(&in_transaction(commands)).await?)?.map_or(Value::Null, Value::Array),
        (1, None) => Value::Array(client.pipeline(commands).await),
        (_, Some(held)) => {
            let mut replies = held.run(&commands).await?;
            if how == 1 { Value::Array(replies) } else { succeeded(replies.pop())? }
        }
        (3, None) => client.script(commands.into_iter().next().unwrap_or_default()).await?,
        (_, None) => client.run(commands.into_iter().next().unwrap_or_default()).await?,
    };
    let mut answer = Answer::default();
    put(&mut answer, value, as_bytes);
    Ok(answer)
}

fn succeeded(reply: Option<Value>) -> Result<Value, Error> {
    match reply {
        Some(Value::Error(error)) => Err(Error::Server(error)),
        reply => Ok(reply.unwrap_or(Value::Null)),
    }
}

async fn hold(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let keys = given.texts().into_iter().map(String::into_bytes).collect();
    let held = Rc::new(client.hold(keys).await?);
    Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.held.add(held))]))
}

async fn subscribe(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let is_pattern = given.flag();
    let topics: BTreeSet<_> = given.texts().into_iter().map(|name| (is_pattern, name)).collect();
    Ok(Answer::of_numbers(vec![client.subscribe(topics).await?]))
}

async fn next(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let Some(message) = client.next_message(given.number()).await? else {
        return Ok(Answer::of_numbers(vec![0]));
    };
    let count = i64::try_from(message.data.len()).unwrap_or(i64::MAX);
    Ok(Answer {
        numbers: vec![1, count],
        texts: vec![message.channel, message.pattern.unwrap_or_default()],
        bytes: vec![Buffer::Outside(message.data)],
    })
}
