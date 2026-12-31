//! The slots of a Redis Cluster: which node has each key, and what to do when it moves.

use crate::resp3::{ServerError, Value};

/// The slots of a cluster.
pub const SLOTS: u16 = 16_384;
/// The most times a command is sent again.
pub(crate) const MOST_ATTEMPTS: u32 = 16;
/// The first wait before a command is sent again, and the longest one, in milliseconds.
const FIRST_WAIT: u32 = 10;
const LONGEST_WAIT: u32 = 1000;

/// CRC-16/XMODEM.
fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, byte| {
        (0..8).fold(
            crc ^ (u16::from(*byte) << 8),
            |crc, _| {
                if crc & 0x8000 == 0 { crc << 1 } else { (crc << 1) ^ 0x1021 }
            },
        )
    })
}

/// The slot of a key. When the key has a text between the first `{` and the next `}`, that text decides.
#[must_use]
pub fn slot(key: &[u8]) -> u16 {
    let tag = key.iter().position(|byte| *byte == b'{').and_then(|start| {
        let rest = &key[start + 1..];
        rest.iter().position(|byte| *byte == b'}').filter(|end| *end > 0).map(|end| &rest[..end])
    });
    crc16(tag.unwrap_or(key)) % SLOTS
}

/// The place of `STREAMS` in a command that reads streams. A group and a consumer may have that name too.
pub(crate) fn streams_at(args: &[&[u8]]) -> Option<usize> {
    let options = if args.first()?.eq_ignore_ascii_case(b"XREADGROUP") { 4 } else { 1 };
    let names = args.iter().enumerate().skip(options);
    names.into_iter().find(|(_, arg)| arg.eq_ignore_ascii_case(b"STREAMS")).map(|(at, _)| at)
}

/// The first key of a command, or `None` for one that any node runs, such as `PING` or `PUBLISH`.
#[must_use]
pub fn first_key<'a>(args: &[&'a [u8]]) -> Option<&'a [u8]> {
    let name = args.first()?.to_ascii_uppercase();
    let at = match name.as_slice() {
        b"PING" | b"PUBLISH" | b"SCRIPT" | b"INFO" | b"TIME" | b"KEYS" | b"SCAN" | b"DBSIZE" | b"CONFIG"
        | b"CLIENT" | b"CLUSTER" | b"COMMAND" | b"ECHO" | b"MULTI" | b"EXEC" | b"DISCARD" | b"UNWATCH" | b"WAIT"
        | b"FUNCTION" | b"ACL" | b"HELLO" | b"AUTH" | b"FLUSHALL" | b"FLUSHDB" | b"RANDOMKEY" | b"PUBSUB"
        | b"BGSAVE" | b"FAILOVER" | b"LATENCY" | b"LOLWUT" | b"MODULE" | b"SHUTDOWN" | b"SLOWLOG" | b"SWAPDB"
        | b"WAITAOF" => {
            return None;
        }
        // The number of keys comes before them.
        b"EVAL" | b"EVALSHA" | b"EVAL_RO" | b"EVALSHA_RO" | b"FCALL" | b"FCALL_RO" | b"BLMPOP" | b"BZMPOP" => {
            if *args.get(2)? == b"0" {
                return None;
            }
            3
        }
        b"XREAD" | b"XREADGROUP" => streams_at(args)? + 1,
        b"MIGRATE" => 3,
        // The number of keys or the name of a subcommand comes before the key.
        b"LMPOP" | b"ZMPOP" | b"SINTERCARD" | b"ZUNION" | b"ZINTER" | b"ZDIFF" | b"ZINTERCARD" | b"XGROUP"
        | b"XINFO" | b"OBJECT" | b"MEMORY" | b"BITOP" | b"MSETEX" => 2,
        _ => 1,
    };
    args.get(at).copied()
}

/// The address of a node.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    /// The name or the address of the machine.
    pub host: String,
    /// The port.
    pub port: u16,
}

impl Node {
    /// The node at `host`, or at that of `asked` when the server does not know its own.
    fn at(host: Option<&str>, port: u16, asked: &Node) -> Self {
        let host = host.filter(|host| !host.is_empty()).unwrap_or(&asked.host);
        Self { host: host.to_owned(), port }
    }
}

/// The nodes that have the slots.
#[derive(Clone, Debug, Default)]
pub struct Slots {
    /// The ranges, as their ends and a node of `nodes`, in order.
    ranges: Vec<(u16, u16, usize)>,
    nodes: Vec<Node>,
}

impl Slots {
    /// Reads the reply to `CLUSTER SLOTS` that the node `asked` gave, or `None` when it is not one.
    #[must_use]
    pub fn read(reply: &Value, asked: &Node) -> Option<Self> {
        let mut slots = Self::default();
        for range in reply.as_array()? {
            let [Value::Integer(first), Value::Integer(last), master, ..] = range.as_array()? else { return None };
            let [host, Value::Integer(port), ..] = master.as_array()? else { return None };
            // A node with `?` has no address that is known, and its slots are asked to any other.
            if host.as_bytes() == Some(b"?") {
                continue;
            }
            let (first, last) = (u16::try_from(*first).ok()?, u16::try_from(*last).ok()?);
            if first > last || last >= SLOTS {
                return None;
            }
            let node = slots.node(Node::at(host.as_str(), u16::try_from(*port).ok()?, asked));
            slots.ranges.push((first, last, node));
        }
        slots.ranges.sort_unstable();
        Some(slots)
    }

    /// The number of `node`, which is new or not.
    fn node(&mut self, node: Node) -> usize {
        self.nodes.iter().position(|known| *known == node).unwrap_or_else(|| {
            self.nodes.push(node);
            self.nodes.len() - 1
        })
    }

    /// The node of a slot, when it is known.
    #[must_use]
    pub fn get(&self, slot: u16) -> Option<&Node> {
        let at = self.ranges.partition_point(|(_, last, _)| *last < slot);
        let (first, _, node) = self.ranges.get(at)?;
        (*first <= slot).then(|| &self.nodes[*node])
    }

    /// The masters, for the commands that go to each one.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Notes that a slot moved.
    pub fn moved(&mut self, slot: u16, node: Node) {
        let node = self.node(node);
        let at = self.ranges.partition_point(|(_, last, _)| *last < slot);
        let mut new = vec![(slot, slot, node)];
        let mut end = at;
        if let Some((first, last, old)) = self.ranges.get(at).copied().filter(|(first, _, _)| *first <= slot) {
            end += 1;
            if first < slot {
                new.insert(0, (first, slot - 1, old));
            }
            if slot < last {
                new.push((slot + 1, last, old));
            }
        }
        self.ranges.splice(at..end, new);
    }
}

/// What to do with a command after an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The slot moved: send the command to the node, and read the slots again.
    Moved(u16, Node),
    /// The slot is moving: send `ASKING` and the command to the node, this time only.
    Ask(Node),
    /// The cluster is changing: send the command again after this many milliseconds.
    Wait(u32),
    /// The error is for whoever sent the command.
    Fail,
}

/// The milliseconds before a command is sent again after `attempts` times.
pub(crate) fn wait(attempts: u32) -> u32 {
    (FIRST_WAIT << attempts.min(7)).min(LONGEST_WAIT)
}

/// What to do after the node `asked` gave `error` to a command that was sent again `attempts` times.
#[must_use]
pub fn step(error: &ServerError, asked: &Node, attempts: u32) -> Step {
    if attempts >= MOST_ATTEMPTS {
        return Step::Fail;
    }
    match error.code.as_str() {
        "MOVED" | "ASK" => match redirection(&error.message, asked) {
            Some((slot, node)) if error.code == "MOVED" => Step::Moved(slot, node),
            Some((_, node)) => Step::Ask(node),
            None => Step::Fail,
        },
        "TRYAGAIN" | "CLUSTERDOWN" => Step::Wait(wait(attempts)),
        _ => Step::Fail,
    }
}

/// The slot and the node of `MOVED 3999 127.0.0.1:6381`.
fn redirection(message: &str, asked: &Node) -> Option<(u16, Node)> {
    let mut words = message.split(' ').skip(1);
    let slot = words.next()?.parse().ok().filter(|slot| *slot < SLOTS)?;
    let (host, port) = words.next()?.rsplit_once(':')?;
    if host == "?" {
        return None;
    }
    Some((slot, Node::at(Some(host), port.parse().ok()?, asked)))
}
