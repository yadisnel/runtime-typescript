//! The messages that a subscriber has not read.

use std::collections::BTreeSet;

use rt_std_redis::connection::Pushes;
use rt_std_redis::error::Error;
use rt_std_redis::resp3::Value;
use rt_std_redis::subscriptions::Subscriptions;

use crate::{run, text};

/// How many messages a subscriber to `channel` reads when a server sends it `count` empty ones, and how it ends.
fn read_of(count: usize, channel: &str) -> (usize, Option<Error>) {
    let subscriptions = Subscriptions::default();
    let (id, _) = subscriptions.add(BTreeSet::from([(false, channel.to_owned())]));
    let pushed = [text("message"), text(channel), Value::Text(Vec::new())];
    for _ in 0..count {
        subscriptions.push(pushed.to_vec());
    }
    subscriptions.end(&Error::Closed);
    let mut read = 0;
    loop {
        match run(subscriptions.next(id)) {
            Ok(Some(message)) => {
                assert_eq!(message.channel, channel);
                read += 1;
            }
            Ok(None) => return (read, None),
            Err(error) => return (read, Some(error)),
        }
    }
}

#[test]
fn messages_without_content_count_too() {
    assert_eq!(read_of(1000, "a"), (1000, Some(Error::Closed)));

    let (read, error) = read_of(1 << 20, "a");
    assert_eq!(error, Some(Error::Slow));
    assert!(read < 1 << 20, "{read} messages");

    let (read, error) = read_of(80, &"c".repeat(1 << 20));
    assert_eq!(error, Some(Error::Slow));
    assert!(read <= 64, "{read} messages of 1 MiB");
}
