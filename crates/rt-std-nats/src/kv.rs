//! The buckets of keys and values, which are streams of `JetStream` with a subject for each key.

use rt_json_core::{Object, Value};
use rt_std_encoding::{Base64, base64};

use crate::jetstream::{Delivery, Error, is_name, json, reply};
use crate::proto::{Headers, Message, header, read_headers};

/// The header that marks a key as deleted.
const OPERATION: &str = "KV-Operation";
/// The error of `JetStream` for a subject without a message.
const NO_MESSAGE: u64 = 10_037;

/// The headers of a message that deletes its key.
pub const DELETE: [(&str, &str); 1] = [(OPERATION, "DEL")];

/// A change of a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The key.
    pub key: String,
    /// The value, or `None` when the key was deleted.
    pub value: Option<Vec<u8>>,
    /// The number of the change in the bucket.
    pub revision: u64,
}

/// A bucket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    name: String,
}

/// Whether `key` is one of a bucket, or a filter of them when `wildcards` are allowed.
fn is_key(key: &str, wildcards: bool) -> bool {
    let fits =
        |byte: u8| byte.is_ascii_alphanumeric() || b"-/_=.".contains(&byte) || (wildcards && b"*>".contains(&byte));
    key.bytes().all(fits) && crate::proto::is_subject(key, wildcards)
}

fn value(headers: &Headers, content: Vec<u8>) -> Option<Vec<u8>> {
    matches!(header(headers, OPERATION), None | Some("PUT")).then_some(content)
}

impl Bucket {
    /// The bucket `name`, or `None` for a name with other characters than letters, digits, hyphens and underscores.
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
        (is_name(name) && name.bytes().all(fits)).then(|| Self { name: name.to_owned() })
    }

    /// The name of its stream.
    #[must_use]
    pub fn stream(&self) -> String {
        format!("KV_{}", self.name)
    }

    /// The stream that makes the bucket: the last value of each key.
    #[must_use]
    pub fn config(&self) -> String {
        let mut config = Object::new();
        config.insert("name", self.stream());
        config.insert("subjects", vec![Value::from(format!("$KV.{}.>", self.name))]);
        config.insert("max_msgs_per_subject", 1_i64);
        config.insert("discard", "new");
        for option in ["allow_rollup_hdrs", "deny_delete", "allow_direct"] {
            config.insert(option, true);
        }
        json(config)
    }

    /// Where the values of `key` are published, or `None` for a key with other characters than letters, digits, and
    /// `-/_=.`, or with an empty part between dots.
    #[must_use]
    pub fn subject(&self, key: &str) -> Option<String> {
        is_key(key, false).then(|| format!("$KV.{}.{key}", self.name))
    }

    /// The content of the request for the last change of `key`, to [`crate::jetstream::message_get`].
    #[must_use]
    pub fn get(&self, key: &str) -> Option<String> {
        let mut content = Object::new();
        content.insert("last_by_subj", self.subject(key)?);
        Some(json(content))
    }

    /// Reads the reply to [`Bucket::get`], or `None` when nobody wrote the key.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn entry(&self, payload: &[u8]) -> Result<Option<Entry>, Error> {
        let reply = match reply(payload) {
            Err(Error::Server { error: NO_MESSAGE, .. }) => return Ok(None),
            other => other?,
        };
        let message = reply.get("message").ok_or(Error::Malformed)?;
        let bytes = |name| {
            let text = message.get(name).and_then(Value::as_str).unwrap_or_default();
            base64::decode(text.as_bytes(), Base64 { url: false, strict: true }).map_err(|_| Error::Malformed)
        };
        let headers = bytes("hdrs")?;
        let headers =
            if headers.is_empty() { Headers::new() } else { read_headers(&headers).map_err(|_| Error::Malformed)?.1 };
        let subject = message.get("subject").and_then(Value::as_str).ok_or(Error::Malformed)?;
        let revision = message.get("seq").and_then(Value::as_u64).ok_or(Error::Malformed)?;
        let key = self.key(subject).ok_or(Error::Malformed)?;
        Ok(Some(Entry { key, value: value(&headers, bytes("data")?), revision }))
    }

    fn key(&self, subject: &str) -> Option<String> {
        Some(subject.strip_prefix("$KV.")?.strip_prefix(&self.name)?.strip_prefix('.')?.to_owned())
    }

    /// The consumer that gives the last change of each key that fits `filter`, and those that come after. `None` for a
    /// filter that is not one.
    #[must_use]
    pub fn watch(&self, filter: Option<&str>) -> Option<Object> {
        let filter = filter.unwrap_or(">");
        if !is_key(filter, true) {
            return None;
        }
        let mut config = Object::new();
        config.insert("filter_subject", format!("$KV.{}.{filter}", self.name));
        config.insert("deliver_policy", "last_per_subject");
        config.insert("ack_policy", "none");
        config.insert("replay_policy", "instant");
        // The server removes the consumer five minutes after nobody asks for messages.
        config.insert("inactive_threshold", 300_000_000_000_i64);
        config.insert("num_replicas", 1_i64);
        config.insert("mem_storage", true);
        Some(config)
    }

    /// The change that a message of [`Bucket::watch`] tells.
    #[must_use]
    pub fn change(&self, message: Message) -> Option<Entry> {
        let revision = Delivery::read(message.reply.as_deref()?)?.sequence;
        Some(Entry { key: self.key(&message.subject)?, value: value(&message.headers, message.payload), revision })
    }
}
