//! The address of a master from the servers of Redis Sentinel.

use std::fmt;

use crate::cluster::Node;
use crate::resp3::Value;

/// The channel where a Sentinel tells that a master changed.
pub const SWITCH_CHANNEL: &str = "+switch-master";

/// Why there is no master.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No Sentinel was reached. This is the last reason.
    Connection(String),
    /// No Sentinel that answered knows the name.
    UnknownName,
    /// The server that the Sentinels give is not a master. A failover is under way, and the client asks again later.
    NotMaster(Node),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Connection(text) => write!(f, "no Sentinel was reached: {text}"),
            Error::UnknownName => f.write_str("no Sentinel knows the name of the master"),
            Error::NotMaster(node) => write!(f, "{}:{} is not a master", node.host, node.port),
        }
    }
}

impl std::error::Error for Error {}

/// The address in the reply to `SENTINEL GET-MASTER-ADDR-BY-NAME`.
fn address(reply: &Value) -> Option<Node> {
    let [host, port] = reply.as_array()? else { return None };
    Some(Node { host: host.as_str()?.to_owned(), port: port.as_str()?.parse().ok()? })
}

/// Finds the master `name`. `send` sends a command to a server and gives its reply, or the reason why there is none.
/// The Sentinel that answers moves to the start of `sentinels`, so the next search starts with it.
///
/// # Errors
///
/// Any of [`Error`]: that of the last Sentinel that answered, or [`Error::Connection`] when none did.
pub async fn master(
    sentinels: &mut [Node],
    name: &str,
    send: impl AsyncFn(&Node, &[&[u8]]) -> Result<Value, String>,
) -> Result<Node, Error> {
    let mut unreached = "there are none".to_owned();
    let mut last = None;
    for at in 0..sentinels.len() {
        let command: [&[u8]; 3] = [b"SENTINEL", b"GET-MASTER-ADDR-BY-NAME", name.as_bytes()];
        let node = match send(&sentinels[at], &command).await {
            Ok(reply) => address(&reply),
            Err(error) => {
                unreached = error;
                continue;
            }
        };
        let Some(node) = node else {
            last = last.or(Some(Error::UnknownName));
            continue;
        };
        // A Sentinel can be late to know of a failover, so the server says what it is.
        let role = send(&node, &[b"ROLE"]).await;
        let role = role.ok().and_then(|role| role.as_array()?.first()?.as_bytes().map(<[u8]>::to_vec));
        if role.as_deref() == Some(b"master") {
            sentinels[..=at].rotate_right(1);
            return Ok(node);
        }
        last = Some(Error::NotMaster(node));
    }
    Err(last.unwrap_or(Error::Connection(unreached)))
}

/// The new address of the master `name` in a message of [`SWITCH_CHANNEL`]: the name, the old host and port, and the new
/// ones.
#[must_use]
pub fn switched(message: &str, name: &str) -> Option<Node> {
    let words: Vec<&str> = message.split(' ').collect();
    let [found, _, _, host, port] = words[..] else { return None };
    if found != name {
        return None;
    }
    Some(Node { host: host.to_owned(), port: port.parse().ok()? })
}
