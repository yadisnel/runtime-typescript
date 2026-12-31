//! `JetStream`: the subjects of its requests, its replies and the acknowledgements.

use std::fmt;

use rt_json_core::{Object, Value, parse, to_string};

const API: &str = "$JS.API";

/// Whether `name` is one of a stream or of a consumer.
#[must_use]
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(|c: char| c.is_whitespace() || c.is_control() || ".*>/\\".contains(c))
}

/// Where a request for a stream goes: `action` is `CREATE`, `UPDATE`, `INFO`, `DELETE` or `PURGE`.
#[must_use]
pub fn stream(action: &str, stream: &str) -> String {
    format!("{API}.STREAM.{action}.{stream}")
}

/// Where a request for a message of a stream goes.
#[must_use]
pub fn message_get(stream: &str) -> String {
    format!("{API}.STREAM.MSG.GET.{stream}")
}

/// Where a request for a consumer goes, and its content: the consumer is made when it is not there. The subject has the
/// filter of `config` when there is one, as the server asks.
#[must_use]
pub fn consumer(stream: &str, name: &str, config: Object) -> (String, String) {
    let mut subject = format!("{API}.CONSUMER.CREATE.{stream}.{name}");
    if let Some(filter) = config.get("filter_subject").and_then(Value::as_str) {
        subject = format!("{subject}.{filter}");
    }
    let mut config = config;
    config.insert("name", name);
    let mut content = Object::new();
    content.insert("stream_name", stream);
    content.insert("config", config);
    (subject, json(content))
}

/// Where a request for what a consumer is goes.
#[must_use]
pub fn consumer_info(stream: &str, name: &str) -> String {
    format!("{API}.CONSUMER.INFO.{stream}.{name}")
}

/// Where a request for the next messages of a consumer goes.
#[must_use]
pub fn next(stream: &str, consumer: &str) -> String {
    format!("{API}.CONSUMER.MSG.NEXT.{stream}.{consumer}")
}

/// The JSON of an object without numbers that JSON does not have.
pub(crate) fn json(object: Object) -> String {
    to_string(&object.into()).unwrap_or_default()
}

/// Why `JetStream` did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The error of the server.
    Server {
        /// The kind, as a status of HTTP.
        code: u64,
        /// The exact error.
        error: u64,
        /// The explanation.
        text: String,
    },
    /// A reply that is not of `JetStream`.
    Malformed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Server { code, error, text } => write!(f, "JetStream refused the request: {text} ({code}, {error})"),
            Error::Malformed => f.write_str("the reply is not one of JetStream"),
        }
    }
}

impl std::error::Error for Error {}

/// Reads the reply to a request.
///
/// # Errors
///
/// Any of [`Error`].
pub fn reply(payload: &[u8]) -> Result<Value, Error> {
    let value = parse(payload).map_err(|_| Error::Malformed)?;
    value.as_object().ok_or(Error::Malformed)?;
    let Some(error) = value.get("error") else { return Ok(value) };
    let number = |name| error.get(name).and_then(Value::as_u64).unwrap_or(0);
    let text = error.get("description").and_then(Value::as_str).unwrap_or_default().to_owned();
    Err(Error::Server { code: number("code"), error: number("err_code"), text })
}

/// Where a published message is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Published {
    /// The stream.
    pub stream: String,
    /// The number of the message in it.
    pub sequence: u64,
    /// Whether the stream had a message with the same identifier.
    pub is_duplicate: bool,
}

/// Reads the reply to a published message.
///
/// # Errors
///
/// Any of [`Error`].
pub fn published(payload: &[u8]) -> Result<Published, Error> {
    let value = reply(payload)?;
    let stream = value.get("stream").and_then(Value::as_str).ok_or(Error::Malformed)?.to_owned();
    let sequence = value.get("seq").and_then(Value::as_u64).ok_or(Error::Malformed)?;
    let is_duplicate = value.get("duplicate").and_then(Value::as_bool).unwrap_or(false);
    Ok(Published { stream, sequence, is_duplicate })
}

/// What a consumer knows of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// The stream.
    pub stream: String,
    /// The consumer.
    pub consumer: String,
    /// How many times the message was delivered.
    pub delivered: u64,
    /// The number of the message in the stream.
    pub sequence: u64,
    /// The time when the stream took it, in nanoseconds since 1970.
    pub time: u64,
    /// How many messages come after it.
    pub pending: u64,
}

impl Delivery {
    /// Reads the subject of the acknowledgement, in its form of 9 parts and in that of 11 or more, with the domain and the
    /// account.
    #[must_use]
    pub fn read(reply: &str) -> Option<Self> {
        let parts: Vec<&str> = reply.strip_prefix("$JS.ACK.")?.split('.').collect();
        let parts = match parts.len() {
            7 => &parts[..],
            9.. => &parts[2..9],
            _ => return None,
        };
        let number = |at: usize| parts[at].parse().ok();
        Some(Self {
            stream: parts[0].to_owned(),
            consumer: parts[1].to_owned(),
            delivered: number(2)?,
            sequence: number(3)?,
            time: number(5)?,
            pending: number(6)?,
        })
    }
}

/// What a consumer does with a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It is done.
    Ack,
    /// Send it again, after this many nanoseconds when there is a delay.
    Nak(Option<u64>),
    /// Never send it again.
    Term,
}

impl Answer {
    /// The content of the reply.
    #[must_use]
    pub fn payload(self) -> String {
        match self {
            Answer::Ack => "+ACK".to_owned(),
            Answer::Nak(None) => "-NAK".to_owned(),
            Answer::Nak(Some(delay)) => format!(r#"-NAK {{"delay":{delay}}}"#),
            Answer::Term => "+TERM".to_owned(),
        }
    }
}

/// The name of a header as the server looks for it. `Headers` has its names in lower case, and the server tells
/// `nats-msg-id` from `Nats-Msg-Id`, which is the only one that it obeys.
#[must_use]
pub fn header_name(name: &str) -> String {
    let is_of_the_server = name.get(..5).is_some_and(|start| start.eq_ignore_ascii_case("nats-"));
    if !is_of_the_server {
        return name.to_owned();
    }
    let word = |word: &str| {
        if word.eq_ignore_ascii_case("ttl") {
            return word.to_ascii_uppercase();
        }
        let mut word = word.to_ascii_lowercase();
        if let Some(first) = word.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        word
    };
    name.split('-').map(word).collect::<Vec<String>>().join("-")
}
