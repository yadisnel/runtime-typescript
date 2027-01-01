//! The messages of the channels, which the subscribers of a core share on one connection.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use rt_abi::calls::Table;
use rt_std_net::wait::Waiters;

use crate::connection::Pushes;
use crate::error::Error;
use crate::resp3::Value;

/// The bytes of messages that a subscriber may leave without reading.
const MOST_BYTES: usize = 64 * 1024 * 1024;

/// A message of a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The channel.
    pub channel: String,
    /// The pattern that the channel fits, for a subscription to patterns.
    pub pattern: Option<String>,
    /// The message.
    pub data: Vec<u8>,
}

impl Message {
    /// The bytes that it takes while nobody reads it. An empty one takes some too.
    fn held(&self) -> usize {
        size_of::<Self>() + self.channel.len() + self.pattern.as_ref().map_or(0, String::len) + self.data.len()
    }
}

/// A channel, or a pattern with `true`.
pub type Topic = (bool, String);

#[derive(Debug, Default)]
struct Subscriber {
    topics: BTreeSet<Topic>,
    messages: VecDeque<Message>,
    bytes: usize,
    ended: Option<Error>,
    /// Who waits for the next message. Each subscriber has its own, so that a message wakes only those that hear it.
    changes: Rc<Waiters>,
}

#[derive(Debug, Default)]
struct State {
    subscribers: Table<Subscriber>,
    /// Who hears each topic.
    listeners: BTreeMap<Topic, BTreeSet<i64>>,
}

/// The subscribers of a client.
#[derive(Debug, Default)]
pub struct Subscriptions {
    state: RefCell<State>,
}

/// The message in what the server pushed, and its topic.
fn message(items: &[Value]) -> Option<(Topic, Message)> {
    let text = |value: &Value| value.as_bytes().map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    let (pattern, channel, data) = match (items.first()?.as_bytes()?, &items[1..]) {
        (b"message", [channel, data]) => (None, text(channel)?, data),
        (b"pmessage", [pattern, channel, data]) => (Some(text(pattern)?), text(channel)?, data),
        _ => return None,
    };
    let topic = pattern.clone().map_or_else(|| (false, channel.clone()), |pattern| (true, pattern));
    Some((topic, Message { channel, pattern, data: data.as_bytes()?.to_vec() }))
}

impl Subscriptions {
    /// Adds a subscriber, and gives its number and the topics that nobody heard before.
    pub fn add(&self, topics: BTreeSet<Topic>) -> (i64, Vec<Topic>) {
        let State { subscribers, listeners } = &mut *self.state.borrow_mut();
        let id = subscribers.add(Subscriber { topics: topics.clone(), ..Subscriber::default() });
        let mut new = Vec::new();
        for topic in topics {
            let ids = listeners.entry(topic.clone()).or_default();
            if ids.is_empty() {
                new.push(topic);
            }
            ids.insert(id);
        }
        (id, new)
    }

    /// Takes a subscriber away, and gives the topics that nobody hears now.
    pub fn remove(&self, id: i64) -> Vec<Topic> {
        let State { subscribers, listeners } = &mut *self.state.borrow_mut();
        let Some(subscriber) = subscribers.take(id) else { return Vec::new() };
        let mut left = Vec::new();
        for topic in subscriber.topics {
            let is_left = listeners.get_mut(&topic).is_some_and(|ids| ids.remove(&id) && ids.is_empty());
            if is_left {
                listeners.remove(&topic);
                left.push(topic);
            }
        }
        subscriber.changes.wake();
        left
    }

    /// The next message of a subscriber, or nothing after [`Subscriptions::remove`].
    ///
    /// # Errors
    ///
    /// The [`Error`] that ended the subscription, after the messages that came before.
    pub async fn next(&self, id: i64) -> Result<Option<Message>, Error> {
        let known = self.state.borrow().subscribers.get(id).map(|subscriber| Rc::clone(&subscriber.changes));
        let Some(changes) = known else { return Ok(None) };
        changes.until(|| self.state.borrow_mut().take(id)).await
    }

    /// Ends those that hear names that the server refused, or patterns with `are_patterns`.
    pub fn refuse(&self, are_patterns: bool, names: &[String], error: &Error) {
        let ids: BTreeSet<i64> = {
            let listeners = &mut self.state.borrow_mut().listeners;
            names.iter().filter_map(|name| listeners.remove(&(are_patterns, name.clone()))).flatten().collect()
        };
        self.end_all(&ids, error);
    }

    fn end_all(&self, ids: &BTreeSet<i64>, error: &Error) {
        let ended = self.state.borrow_mut().change(ids, |subscriber| {
            subscriber.ended.get_or_insert_with(|| error.clone());
        });
        for changes in ended {
            changes.wake();
        }
    }
}

impl State {
    /// What a subscriber gets now, if anything.
    fn take(&mut self, id: i64) -> Option<Result<Option<Message>, Error>> {
        let Some(mut subscriber) = self.subscribers.take(id) else { return Some(Ok(None)) };
        let found = match subscriber.messages.pop_front() {
            Some(message) => {
                subscriber.bytes -= message.held();
                Some(Ok(Some(message)))
            }
            None => subscriber.ended.clone().map(Err),
        };
        self.subscribers.put_back(id, subscriber);
        found
    }

    /// Changes some subscribers, and gives who waits for them.
    fn change(&mut self, ids: &BTreeSet<i64>, mut how: impl FnMut(&mut Subscriber)) -> Vec<Rc<Waiters>> {
        let mut waiting = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(mut subscriber) = self.subscribers.take(*id) else { continue };
            how(&mut subscriber);
            waiting.push(Rc::clone(&subscriber.changes));
            self.subscribers.put_back(*id, subscriber);
        }
        waiting
    }

    fn give(&mut self, topic: &Topic, message: &Message) -> Vec<Rc<Waiters>> {
        let Some(ids) = self.listeners.get(topic).cloned() else { return Vec::new() };
        self.change(&ids, |subscriber| {
            if subscriber.ended.is_none() {
                subscriber.bytes += message.held();
                subscriber.messages.push_back(message.clone());
                if subscriber.bytes > MOST_BYTES {
                    subscriber.ended = Some(Error::Slow);
                }
            }
        })
    }
}

impl Pushes for Subscriptions {
    fn push(&self, items: Vec<Value>) {
        if let Some((topic, message)) = message(&items) {
            let waiting = self.state.borrow_mut().give(&topic, &message);
            for changes in waiting {
                changes.wake();
            }
        }
    }

    fn end(&self, error: &Error) {
        let ids: BTreeSet<i64> =
            std::mem::take(&mut self.state.borrow_mut().listeners).into_values().flatten().collect();
        self.end_all(&ids, error);
    }
}
