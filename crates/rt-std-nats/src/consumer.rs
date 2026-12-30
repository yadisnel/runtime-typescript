//! The requests of `JetStream` over a session, and the messages that a consumer gives.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rt_json_core::{Object, Value};
use rt_std_net::link::Limit;

use crate::error::Error;
use crate::jetstream::{self, Published};
use crate::kv::{Bucket, DELETE, Entry};
use crate::proto::Message;
use crate::pull::{Pull, Request, Taken};
use crate::session::{Session, unique};

/// How long a request to `JetStream` waits.
const WAIT: Duration = Duration::from_secs(5);
/// How long the requests of an endless consumer wait, and how often the server says that it is there.
const EXPIRES: Duration = Duration::from_secs(30);
const HEARTBEAT: Duration = Duration::from_secs(5);
/// The messages that an endless consumer asks for.
const BATCH: u64 = 100;
/// The error of `JetStream` for a consumer that does not exist.
const NO_CONSUMER: u64 = 10_014;
/// Those for a change that is not the last one of its key, with its number and without it.
const NOT_LAST: [u64; 2] = [10_071, 10_164];
/// The header with the number of the last change that a write expects.
const EXPECTED: &str = "Nats-Expected-Last-Subject-Sequence";
/// The number of the change before the first one.
const NO_CHANGE: u64 = 0;

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

/// Sends a request to `JetStream` and reads its reply.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn ask(session: &Rc<Session>, subject: &str, content: &str) -> Result<Value, Error> {
    let reply = session.request(subject, &[], content.as_bytes(), WAIT).await?;
    Ok(jetstream::reply(&reply.payload)?)
}

/// Publishes a message in a stream.
///
/// # Errors
///
/// Any of [`Error`]: [`Error::NoResponders`] when no stream has the subject.
pub async fn publish(
    session: &Rc<Session>,
    subject: &str,
    headers: &[(&str, &str)],
    payload: &[u8],
) -> Result<Published, Error> {
    let reply = session.request(subject, headers, payload, WAIT).await?;
    Ok(jetstream::published(&reply.payload)?)
}

/// Makes a consumer, or finds the one with that name when there is no `config`.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn make(session: &Rc<Session>, stream: &str, name: &str, config: Option<Object>) -> Result<(), Error> {
    if !jetstream::is_name(stream) || !jetstream::is_name(name) {
        return Err(Error::Config(format!("{stream:?} and {name:?} are not the names of a stream and a consumer")));
    }
    if config.is_none() {
        match ask(session, &jetstream::consumer_info(stream, name), "").await {
            Err(Error::JetStream(jetstream::Error::Server { error: NO_CONSUMER, .. })) => {}
            ended => return ended.map(drop),
        }
    }
    let mut config = config.unwrap_or_default();
    config.insert("durable_name", name);
    config.insert("ack_policy", "explicit");
    let (subject, content) = jetstream::consumer(stream, name, config);
    ask(session, &subject, &content).await.map(drop)
}

/// The messages that a loop asks a consumer for.
pub struct Puller {
    session: Rc<Session>,
    sid: u64,
    /// Where the messages come.
    inbox: String,
    /// Where the requests go.
    subject: String,
    pull: RefCell<Pull>,
    /// When a fetch ends, or nothing for an endless consumer.
    ends: Option<Limit>,
}

impl Puller {
    fn new(session: &Rc<Session>, stream: &str, name: &str, ends: Option<Limit>) -> Result<Self, Error> {
        let inbox = format!("_INBOX.{}", unique()?);
        Ok(Self {
            session: Rc::clone(session),
            sid: session.subscribe(&inbox, None, None)?,
            inbox,
            subject: jetstream::next(stream, name),
            pull: RefCell::new(Pull::new(0)),
            ends,
        })
    }

    /// Asks for `most` messages and waits `expires` for them.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn fetch(session: &Rc<Session>, stream: &str, name: &str, most: u64, expires: Duration) -> Result<Self, Error> {
        // The server ends the request. Without a connection nobody does.
        let puller = Self::new(session, stream, name, Some(Limit::after(Some(expires + WAIT))))?;
        puller.pull.replace(Pull::new(most));
        puller.ask(Request { batch: most, expires: nanos(expires), heartbeat: None })?;
        Ok(puller)
    }

    /// Asks for messages until it is dropped.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn endless(session: &Rc<Session>, stream: &str, name: &str) -> Result<Self, Error> {
        let puller = Self::new(session, stream, name, None)?;
        let mut pull = Pull::new(BATCH);
        // Nothing is on its way yet.
        pull.reset();
        puller.pull.replace(pull);
        Ok(puller)
    }

    fn ask(&self, request: Request) -> Result<(), Error> {
        self.session.publish(&self.subject, Some(&self.inbox), &[], request.payload().as_bytes())
    }

    /// The next message, or nothing at the end.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub async fn next(&self) -> Result<Option<Message>, Error> {
        loop {
            let message = match self.ends {
                Some(_) if self.pull.borrow().missing() == 0 => None,
                Some(limit) => match limit.on("fetch", async { Ok(self.session.next(self.sid).await) }).await {
                    Ok(message) => message?,
                    Err(_) => None,
                },
                None => match self.next_endless().await? {
                    Some(message) => message,
                    None => continue,
                },
            };
            let Some(message) = message else { return Ok(None) };
            let taken = self.pull.borrow_mut().take(&message);
            match taken {
                Taken::Message => return Ok(Some(message)),
                Taken::Failed(text) => return Err(Error::Consumer(text)),
                Taken::End if self.ends.is_some() => return Ok(None),
                Taken::End | Taken::Heartbeat => {}
            }
        }
    }

    /// The next message of an endless consumer, or nothing when the server is silent and the requests go again.
    async fn next_endless(&self) -> Result<Option<Option<Message>>, Error> {
        let more = self.pull.borrow_mut().refill();
        if let Some(batch) = more {
            self.ask(Request { batch, expires: nanos(EXPIRES), heartbeat: Some(nanos(HEARTBEAT)) })?;
        }
        let limit = Limit::after(Some(HEARTBEAT * 2));
        if let Ok(message) = limit.on("fetch", async { Ok(self.session.next(self.sid).await) }).await {
            return message.map(Some);
        }
        self.pull.borrow_mut().reset();
        Ok(None)
    }
}

impl Drop for Puller {
    fn drop(&mut self) {
        self.session.unsubscribe(self.sid);
    }
}

fn wrong_key(key: &str) -> Error {
    Error::Config(format!("{key:?} is not a key of a bucket"))
}

/// The value of a key, or nothing when it has none.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn get(session: &Rc<Session>, bucket: &Bucket, key: &str) -> Result<Option<Entry>, Error> {
    Ok(last(session, bucket, key).await?.filter(|entry| entry.value.is_some()))
}

/// The last change of a key, which may have deleted it.
async fn last(session: &Rc<Session>, bucket: &Bucket, key: &str) -> Result<Option<Entry>, Error> {
    let content = bucket.get(key).ok_or_else(|| wrong_key(key))?;
    let subject = jetstream::message_get(&bucket.stream());
    let reply = session.request(&subject, &[], content.as_bytes(), WAIT).await?;
    Ok(bucket.entry(&reply.payload)?)
}

/// Writes a value if the last change of its key is `revision`. Gives the number of the change, or `None` if it is not.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn replace(
    session: &Rc<Session>,
    bucket: &Bucket,
    key: &str,
    value: &[u8],
    revision: u64,
) -> Result<Option<u64>, Error> {
    let subject = bucket.subject(key).ok_or_else(|| wrong_key(key))?;
    match publish(session, &subject, &[(EXPECTED, &revision.to_string())], value).await {
        Ok(stored) => Ok(Some(stored.sequence)),
        Err(Error::JetStream(jetstream::Error::Server { error, .. })) if NOT_LAST.contains(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Writes a value if its key has none. Gives the number of the change, or `None` if it has one.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn create(session: &Rc<Session>, bucket: &Bucket, key: &str, value: &[u8]) -> Result<Option<u64>, Error> {
    let made = replace(session, bucket, key, value, NO_CHANGE).await?;
    if made.is_some() {
        return Ok(made);
    }
    // One that was deleted has the change that deleted it.
    match last(session, bucket, key).await? {
        Some(Entry { value: None, revision, .. }) => replace(session, bucket, key, value, revision).await,
        _ => Ok(None),
    }
}

/// Writes a value, or deletes the key without one. Gives the number of the change.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn put(session: &Rc<Session>, bucket: &Bucket, key: &str, value: Option<&[u8]>) -> Result<u64, Error> {
    let subject = bucket.subject(key).ok_or_else(|| wrong_key(key))?;
    let headers: &[(&str, &str)] = if value.is_some() { &[] } else { &DELETE };
    Ok(publish(session, &subject, headers, value.unwrap_or_default()).await?.sequence)
}

/// The changes of the keys that fit `filter`.
///
/// # Errors
///
/// Any of [`Error`].
pub async fn watch(session: &Rc<Session>, bucket: &Bucket, filter: Option<&str>) -> Result<Puller, Error> {
    let config = bucket.watch(filter).ok_or_else(|| wrong_key(filter.unwrap_or_default()))?;
    let (stream, name) = (bucket.stream(), unique()?);
    let (subject, content) = jetstream::consumer(&stream, &name, config);
    ask(session, &subject, &content).await?;
    Puller::endless(session, &stream, &name)
}
