//! The operations that `std/nats/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Buffer, Ended, Module, Table};
use rt_json_core::{Object, Value};
use rt_std_net::{ClientOptions, Staples};

use crate::consumer::{self, Puller};
use crate::error::Error;
use crate::jetstream::{self, Delivery};
use crate::kv::Bucket;
use crate::proto::Message;
use crate::servers::Server;
use crate::session::{Identity, Options, Session};

/// The module that `rt_nats_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end };

/// An operation; its number is its place. The comments say what each one takes after the client and what it gives. A
/// message is as [`message`] writes it, and headers are how many they are and then each name and its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes the options, as [`options`] reads them, and no client. Gives its number.
    Connect,
    /// Takes the nanoseconds to wait, the subject and the content. Gives the reply.
    Request,
    /// Takes a subscription. Gives 1 and its next message, or 0 at the end.
    Next,
    /// Waits until the server has read all.
    Flush,
    /// Ends the subscriptions, and closes the client.
    Drain,
    /// Takes the subject, the headers and the content. Gives the number of the message and whether it was there; and the
    /// stream.
    Store,
    /// Takes the configuration of a stream, as [`stream_config`] reads it. Gives its messages, its bytes, the numbers of the
    /// first and the last message, and its consumers.
    AddStream,
    /// Takes the stream, the name and the configuration of a consumer, as [`consumer_config`] reads it.
    AddConsumer,
    /// Takes a loop over a consumer. Gives 1 and its next message, or 0 at the end; and then what [`Delivery`] says: how
    /// many times it was delivered, its number and its time.
    Pull,
    /// Takes a bucket, which must exist.
    Bucket,
    /// Takes a bucket and a key. Gives 1, the number of the change, and the value; or 0.
    Get,
    /// Takes whether there is a value, a bucket, a key and the value. Gives the number of the change.
    Put,
    /// Takes whether there is a filter, a bucket and the filter. Gives the number of a loop.
    Watch,
    /// Takes a loop of [`Operation::Watch`]. Gives 1, the number of the change, whether there is a value, the key and the
    /// value; or 0 at the end.
    Change,
    /// Takes whether there is a subject for the reply, the subject, that one, the headers and the content. This operation and
    /// the next ones never wait.
    Publish,
    /// Takes the most messages or -1, whether there is a queue, the subject and the queue. Gives the number of the
    /// subscription.
    Subscribe,
    /// Takes a subscription.
    Unsubscribe,
    /// Takes how many messages or -1 for a loop without end, the nanoseconds to wait for them, the stream and the consumer.
    /// Gives the number of the loop.
    Loop,
    /// Takes a loop.
    EndLoop,
    /// Takes nothing.
    Close,
    /// Takes the number of the change that it replaces, or -1 when the key has no value, a bucket, a key and the value.
    /// Gives 1 and the number of the change; or 0 when the key has another one.
    Replace,
}

impl Operation {
    const ALL: [Self; 21] = [
        Self::Connect,
        Self::Request,
        Self::Next,
        Self::Flush,
        Self::Drain,
        Self::Store,
        Self::AddStream,
        Self::AddConsumer,
        Self::Pull,
        Self::Bucket,
        Self::Get,
        Self::Put,
        Self::Watch,
        Self::Change,
        Self::Publish,
        Self::Subscribe,
        Self::Unsubscribe,
        Self::Loop,
        Self::EndLoop,
        Self::Close,
        Self::Replace,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

/// A loop over the messages of a consumer, and the bucket of its keys when it watches one.
struct Loop {
    puller: Puller,
    bucket: Option<Bucket>,
}

#[derive(Default)]
struct Open {
    clients: Table<Rc<Session>>,
    loops: Table<Rc<Loop>>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

type Given = Result<Answer, Error>;

fn failed(error: &Error) -> Answer {
    Answer::of_texts(vec![error.to_string(), error.code().to_owned()])
}

fn start(asked: Asked) {
    rt_std_net::link::answer(asked.id, serve(asked));
}

fn at_end(asked: &Asked) -> AtEnd {
    match Operation::of(asked) {
        // Other requests may wait for the same client.
        Some(Operation::Connect) => AtEnd::Finishes,
        Some(Operation::Drain) => AtEnd::Closes,
        _ => AtEnd::Follows,
    }
}

fn stop() {
    let Open { clients, loops } = OPEN.take();
    drop(loops);
    clients.into_values().for_each(|client| client.close());
}

fn signed(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

/// Runs the operation that a call asks for.
///
/// # Errors
///
/// The message and the code of the error.
pub async fn serve(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let given = &mut given;
    let answer = match operation {
        Some(Operation::Connect) => connect(given).await,
        Some(Operation::Request) => request(given).await,
        Some(Operation::Next) => next(given).await,
        Some(Operation::Flush) => flush(given).await,
        Some(Operation::Drain) => drain(given).await,
        Some(Operation::Store) => store(given).await,
        Some(Operation::AddStream) => add_stream(given).await,
        Some(Operation::AddConsumer) => add_consumer(given).await,
        Some(Operation::Pull) => pull(given).await,
        Some(Operation::Bucket) => open_bucket(given).await,
        Some(Operation::Get) => get(given).await,
        Some(Operation::Put) => put(given).await,
        Some(Operation::Replace) => replace(given).await,
        Some(Operation::Watch) => watch(given).await,
        Some(Operation::Change) => change(given).await,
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
    let given = &mut given;
    let answer = match operation {
        Some(Operation::Publish) => publish(given),
        Some(Operation::Subscribe) => subscribe(given),
        Some(Operation::Unsubscribe) => client(given).map(|client| {
            client.unsubscribe(given.given().unwrap_or_default());
            Answer::default()
        }),
        Some(Operation::Loop) => start_loop(given),
        Some(Operation::EndLoop) => {
            given.number();
            drop(OPEN.with_borrow_mut(|open| open.loops.take(given.number())));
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

fn client(given: &mut Arguments) -> Result<Rc<Session>, Error> {
    let id = given.number();
    OPEN.with_borrow(|open| open.clients.get(id).cloned()).ok_or(Error::Closed)
}

fn wait(given: &mut Arguments) -> Duration {
    Duration::from_nanos(given.given().unwrap_or_default())
}

fn headers(given: &mut Arguments) -> Vec<(String, String)> {
    (0..given.number()).map(|_| (jetstream::header_name(&given.text()), given.text())).collect()
}

fn borrowed(headers: &[(String, String)]) -> Vec<(&str, &str)> {
    headers.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect()
}

fn servers(given: &mut Arguments) -> Result<Vec<Server>, Error> {
    let urls = (0..given.number()).map(|_| given.text());
    urls.map(|url| Server::parse(&url).ok_or_else(|| Error::Config(format!("{url:?} is not a server of NATS"))))
        .collect()
}

/// Reads how many servers there are and their URLs, and the name or an empty text; who the client is (0 for nobody, 1 with
/// a token, 2 with a user, 3 with a seed and 4 with a file) and two texts; whether it reconnects and needs TLS; and `ca`,
/// `cert`, `key` and `crl`, whether only 1.3 is taken and any certificate is, and the staples.
fn options(given: &mut Arguments) -> Result<Options, Error> {
    let servers = servers(given)?;
    let name = Some(given.text()).filter(|name| !name.is_empty());
    let (kind, first, second) = (given.number(), given.text(), given.text());
    let identity = match kind {
        1 => Identity::Token(first),
        2 => Identity::User(first, second),
        3 => Identity::Key(first),
        4 => Identity::Credentials(first),
        _ => Identity::None,
    };
    let (reconnects, needs_tls) = (given.flag(), given.flag());
    let tls = ClientOptions {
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
    };
    Ok(Options { servers, name, identity, tls, needs_tls, reconnects })
}

async fn connect(given: &mut Arguments) -> Given {
    let session = Session::connect(options(given)?).await?;
    Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.clients.add(session))]))
}

/// Writes 1, the length of the content and how many headers there are; the subject, where the reply goes or an empty text,
/// and the name and the value of each header; and the content.
fn message(message: Message) -> Answer {
    let numbers = vec![1, signed(message.payload.len() as u64), signed(message.headers.len() as u64)];
    let mut texts = vec![message.subject, message.reply.unwrap_or_default()];
    texts.extend(message.headers.into_iter().flat_map(|(name, value)| [name, value]));
    Answer { numbers, texts, bytes: vec![Buffer::Outside(message.payload)] }
}

fn none() -> Answer {
    Answer::of_numbers(vec![0])
}

async fn request(given: &mut Arguments) -> Given {
    let (client, wait) = (client(given)?, wait(given));
    client.request(&given.text(), &[], &given.data(), wait).await.map(message)
}

async fn next(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let next = client.next(given.given().unwrap_or_default()).await?;
    Ok(next.map_or_else(none, message))
}

async fn flush(given: &mut Arguments) -> Given {
    client(given)?.flush().await.map(|()| Answer::default())
}

async fn drain(given: &mut Arguments) -> Given {
    client(given)?.drain().await.map(|()| Answer::default())
}

async fn store(given: &mut Arguments) -> Given {
    let (client, subject, headers) = (client(given)?, given.text(), headers(given));
    let stored = consumer::publish(&client, &subject, &borrowed(&headers), &given.data()).await?;
    let numbers = vec![signed(stored.sequence), stored.is_duplicate.into()];
    Ok(Answer { numbers, ..Answer::of_texts(vec![stored.stream]) })
}

/// Adds an integer that the program gave.
fn insert(config: &mut Object, name: &str, value: Option<i64>) {
    if let Some(value) = value.filter(|value| *value >= 0) {
        config.insert(name, value);
    }
}

fn choose(names: [&'static str; 3], place: i64) -> &'static str {
    usize::try_from(place).ok().and_then(|place| names.get(place)).unwrap_or(&names[0])
}

/// Reads the name; how many subjects there are and each one; what the messages wait for (0 for the limits, 1 for the
/// consumers and 2 for one of them) and whether they stay in memory; and the most messages, the most bytes, the nanoseconds
/// that a message stays, the copies, and the nanoseconds in which an identifier is not repeated, with -1 for none.
fn stream_config(given: &mut Arguments) -> Object {
    let mut config = Object::new();
    config.insert("name", given.text());
    let subjects: Vec<Value> = (0..given.number()).map(|_| Value::from(given.text())).collect();
    config.insert("subjects", subjects);
    config.insert("retention", choose(["limits", "interest", "workqueue"], given.number()));
    config.insert("storage", if given.flag() { "memory" } else { "file" });
    for name in ["max_msgs", "max_bytes", "max_age", "num_replicas", "duplicate_window"] {
        insert(&mut config, name, given.given());
    }
    config
}

async fn add_stream(given: &mut Arguments) -> Given {
    let (client, config) = (client(given)?, stream_config(given));
    let name = config.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
    if !jetstream::is_name(&name) {
        return Err(Error::Config(format!("{name:?} is not the name of a stream")));
    }
    let info = consumer::ask(&client, &jetstream::stream("CREATE", &name), &jetstream::json(config)).await?;
    let state = info.get("state").ok_or(jetstream::Error::Malformed)?;
    let number = |name| state.get(name).and_then(Value::as_u64).map_or(0, signed);
    let names = ["messages", "bytes", "first_seq", "last_seq", "consumer_count"];
    Ok(Answer::of_numbers(names.into_iter().map(number).collect()))
}

/// Reads whether there is a configuration; and then whether there is a filter and the filter, the first message (0 for all,
/// 1 for the last one and 2 for the new ones), and the nanoseconds to acknowledge one, the most times that it is delivered
/// and the most messages without an acknowledgement, with -1 for none.
fn consumer_config(given: &mut Arguments) -> Option<Object> {
    given.flag().then(|| {
        let mut config = Object::new();
        if given.flag() {
            config.insert("filter_subject", given.text());
        }
        config.insert("deliver_policy", choose(["all", "last", "new"], given.number()));
        for name in ["ack_wait", "max_deliver", "max_ack_pending"] {
            insert(&mut config, name, given.given());
        }
        config
    })
}

async fn add_consumer(given: &mut Arguments) -> Given {
    let (client, stream, name) = (client(given)?, given.text(), given.text());
    let config = consumer_config(given);
    consumer::make(&client, &stream, &name, config).await.map(|()| Answer::default())
}

fn keep(puller: Puller, bucket: Option<Bucket>) -> Answer {
    let id = OPEN.with_borrow_mut(|open| open.loops.add(Rc::new(Loop { puller, bucket })));
    Answer::of_numbers(vec![id])
}

fn start_loop(given: &mut Arguments) -> Given {
    let client = client(given)?;
    let most: Option<u64> = given.given();
    let (wait, stream, name) = (wait(given), given.text(), given.text());
    let puller = match most {
        Some(most) => Puller::fetch(&client, &stream, &name, most, wait),
        None => Puller::endless(&client, &stream, &name),
    };
    Ok(keep(puller?, None))
}

/// The loop of a call, whose first number is the client.
fn running(given: &mut Arguments) -> Result<Rc<Loop>, Error> {
    client(given)?;
    let id = given.number();
    OPEN.with_borrow(|open| open.loops.get(id).cloned()).ok_or(Error::Closed)
}

async fn pull(given: &mut Arguments) -> Given {
    let Some(found) = running(given)?.puller.next().await? else { return Ok(none()) };
    let delivery = found.reply.as_deref().and_then(Delivery::read).ok_or(jetstream::Error::Malformed)?;
    let mut answer = message(found);
    answer.numbers.extend([delivery.delivered, delivery.sequence, delivery.time].map(signed));
    Ok(answer)
}

fn bucket(given: &mut Arguments) -> Result<Bucket, Error> {
    let name = given.text();
    Bucket::new(&name).ok_or_else(|| Error::Config(format!("{name:?} is not the name of a bucket")))
}

async fn open_bucket(given: &mut Arguments) -> Given {
    let (client, bucket) = (client(given)?, bucket(given)?);
    // A bucket that is there answers with its stream, whatever its limits are.
    let info = consumer::ask(&client, &jetstream::stream("INFO", &bucket.stream()), "").await;
    if let Err(Error::JetStream(jetstream::Error::Server { code: 404, .. })) = info {
        let subject = jetstream::stream("CREATE", &bucket.stream());
        return consumer::ask(&client, &subject, &bucket.config()).await.map(|_| Answer::default());
    }
    info.map(|_| Answer::default())
}

async fn get(given: &mut Arguments) -> Given {
    let (client, bucket) = (client(given)?, bucket(given)?);
    let Some(entry) = consumer::get(&client, &bucket, &given.text()).await? else { return Ok(none()) };
    let value = entry.value.unwrap_or_default();
    let numbers = vec![1, signed(value.len() as u64), signed(entry.revision)];
    Ok(Answer { numbers, texts: Vec::new(), bytes: vec![Buffer::Outside(value)] })
}

async fn put(given: &mut Arguments) -> Given {
    let (client, has_value, bucket) = (client(given)?, given.flag(), bucket(given)?);
    let (key, value) = (given.text(), has_value.then(|| given.data()));
    let revision = consumer::put(&client, &bucket, &key, value.as_deref()).await?;
    Ok(Answer::of_numbers(vec![signed(revision)]))
}

async fn replace(given: &mut Arguments) -> Given {
    let (client, revision, bucket) = (client(given)?, given.given::<u64>(), bucket(given)?);
    let (key, value) = (given.text(), given.data());
    let written = match revision {
        Some(revision) => consumer::replace(&client, &bucket, &key, &value, revision).await?,
        None => consumer::create(&client, &bucket, &key, &value).await?,
    };
    Ok(written.map_or_else(none, |revision| Answer::of_numbers(vec![1, signed(revision)])))
}

async fn watch(given: &mut Arguments) -> Given {
    let (client, has_filter, bucket) = (client(given)?, given.flag(), bucket(given)?);
    let filter = has_filter.then(|| given.text());
    Ok(keep(consumer::watch(&client, &bucket, filter.as_deref()).await?, Some(bucket)))
}

async fn change(given: &mut Arguments) -> Given {
    let watching = running(given)?;
    let Some(bucket) = &watching.bucket else { return Err(Error::Closed) };
    loop {
        let Some(message) = watching.puller.next().await? else { return Ok(none()) };
        let Some(entry) = bucket.change(message) else { continue };
        let is_there = entry.value.is_some();
        let value = entry.value.unwrap_or_default();
        let numbers = vec![1, signed(value.len() as u64), signed(entry.revision), is_there.into()];
        return Ok(Answer { numbers, texts: vec![entry.key], bytes: vec![Buffer::Outside(value)] });
    }
}

fn publish(given: &mut Arguments) -> Given {
    let (client, has_reply, subject, reply) = (client(given)?, given.flag(), given.text(), given.text());
    let headers = headers(given);
    client.publish(&subject, has_reply.then_some(reply.as_str()), &borrowed(&headers), &given.data())?;
    Ok(Answer::default())
}

fn subscribe(given: &mut Arguments) -> Given {
    let (client, most, has_queue) = (client(given)?, given.given(), given.flag());
    let (subject, queue) = (given.text(), given.text());
    let sid = client.subscribe(&subject, has_queue.then_some(queue.as_str()), most)?;
    Ok(Answer::of_numbers(vec![signed(sid)]))
}
