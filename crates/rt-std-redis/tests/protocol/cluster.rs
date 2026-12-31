//! The slots of a cluster.

use rt_std_redis::cluster::{Node, SLOTS, Slots, Step, first_key, slot, step};
use rt_std_redis::resp3::{Decoder, ServerError, Value};

use crate::{Numbers, node};

#[test]
fn a_key_has_the_slot_that_the_server_gives() {
    // The value of the check of CRC-16/XMODEM, and the examples of `CLUSTER KEYSLOT`.
    assert_eq!(slot(b"123456789"), 0x31c3 % SLOTS);
    for (key, expected) in [("somekey", 11058), ("foo{hash_tag}", 2515), ("bar{hash_tag}", 2515), ("", 0)] {
        assert_eq!(slot(key.as_bytes()), expected, "{key}");
    }
    // The examples of the specification of the cluster.
    assert_eq!(slot(b"{user1000}.following"), slot(b"user1000"));
    assert_eq!(slot(b"foo{{bar}}zap"), slot(b"{bar"));
    assert_eq!(slot(b"foo{bar}{zap}"), slot(b"bar"));
    // The slot of the whole key, from `binascii.crc_hqx` of Python.
    assert_eq!(slot(b"foo{}{bar}"), 8363);
    assert_ne!(slot(b"foo{bar"), slot(b"bar"));
}

#[test]
fn the_first_key_of_a_command_decides_its_node() {
    for (command, key) in [
        ("GET k", Some("k")),
        ("mset k 1 j 2", Some("k")),
        ("PING", None),
        ("publish c m", None),
        ("SCAN 0", None),
        ("EVAL s 2 k j a", Some("k")),
        ("EVALSHA s 0 a", None),
        ("EVAL s", None),
        ("LMPOP 2 k j LEFT", Some("k")),
        ("BLMPOP 0 2 k j LEFT", Some("k")),
        ("BLPOP k j 0", Some("k")),
        ("XREAD COUNT 2 streams k 0", Some("k")),
        ("XREADGROUP GROUP g c STREAMS k >", Some("k")),
        ("XREAD COUNT 2", None),
        ("XGROUP CREATE k g $", Some("k")),
        ("XREADGROUP GROUP streams c STREAMS k >", Some("k")),
        ("MIGRATE host 6379 k 0 100", Some("k")),
        ("MSETEX 1 k v", Some("k")),
        ("SLOWLOG GET", None),
        ("GET", None),
        ("", None),
    ] {
        let args: Vec<&[u8]> = command.split(' ').filter(|word| !word.is_empty()).map(str::as_bytes).collect();
        assert_eq!(first_key(&args), key.map(str::as_bytes), "{command}");
    }
}

fn reply(bytes: &str) -> Value {
    let mut decoder = Decoder::default();
    decoder.feed(bytes.replace(' ', "\r\n").as_bytes());
    decoder.next_value().expect("a value").expect("whole")
}

#[test]
fn the_slots_come_from_the_reply_of_a_node() {
    let asked = node("proxy", 1);
    let master = "*4 $1 a :7000 +id %0 ";
    let replica = "*4 $1 z :7009 +id %0 ";
    let slots = reply(&format!(
        "*4 *4 :5461 :10922 {master}{replica}*3 :0 :100 *3 _ :7001 +id *3 :101 :200 *3 $0  :7002 +id *3 :300 :400 *3 $1 ? :7003 +id "
    ));
    let slots = Slots::read(&slots, &asked).expect("slots");
    assert_eq!(slots.nodes(), [node("a", 7000), node("proxy", 7001), node("proxy", 7002)]);
    for (slot, expected) in [
        (0, Some(node("proxy", 7001))),
        (100, Some(node("proxy", 7001))),
        (101, Some(node("proxy", 7002))),
        (201, None),
        (350, None),
        (5461, Some(node("a", 7000))),
        (10922, Some(node("a", 7000))),
        (10923, None),
    ] {
        assert_eq!(slots.get(slot).cloned(), expected, "{slot}");
    }
    for wrong in [
        ":1 ",
        "*1 :1 ",
        "*1 *2 :0 :1 ",
        "*1 *3 :0 :1 _ ",
        "*1 *3 :0 :1 *1 +a ",
        "*1 *3 :0 :16384 *2 +a :1 ",
        "*1 *3 :5 :4 *2 +a :1 ",
        "*1 *3 :-1 :4 *2 +a :1 ",
        "*1 *3 :0 :70000 *2 +a :1 ",
        "*1 *3 :0 :4 *2 +a :70000 ",
    ] {
        assert!(Slots::read(&reply(wrong), &asked).is_none(), "{wrong}");
    }
}

#[test]
fn the_slots_that_move_are_as_in_a_table() {
    let mut numbers = Numbers(3);
    let mut slots = Slots::read(&reply("*1 *3 :10 :60 *2 +a :1 "), &node("a", 1)).expect("slots");
    let mut table: Vec<Option<Node>> = (0..80).map(|slot| (10..=60).contains(&slot).then(|| node("a", 1))).collect();
    for _ in 0..2000 {
        let (slot, port) = (numbers.below(80), numbers.below(4));
        let to = node("a", u16::try_from(port).expect("a port"));
        slots.moved(u16::try_from(slot).expect("a slot"), to.clone());
        table[slot] = Some(to);
        let found: Vec<Option<Node>> = (0..80).map(|slot| slots.get(slot).cloned()).collect();
        assert_eq!(found, table);
    }
    assert_eq!(slots.nodes().len(), 4);
}

#[test]
fn an_error_of_the_cluster_says_where_the_command_goes() {
    let asked = node("10.0.0.1", 6379);
    let after = |message: &str, attempts| {
        let code = message.split(' ').next().unwrap_or_default().to_owned();
        step(&ServerError { code, message: message.to_owned() }, &asked, attempts)
    };
    assert_eq!(after("MOVED 3999 127.0.0.1:6381", 0), Step::Moved(3999, node("127.0.0.1", 6381)));
    assert_eq!(after("MOVED 3999 :6380", 15), Step::Moved(3999, node("10.0.0.1", 6380)));
    assert_eq!(after("ASK 1 ::1:6381", 0), Step::Ask(node("::1", 6381)));
    for (attempts, wait) in [(0, 10), (1, 20), (6, 640), (7, 1000), (15, 1000)] {
        assert_eq!(after("TRYAGAIN Multiple keys", attempts), Step::Wait(wait));
    }
    assert_eq!(after("CLUSTERDOWN The cluster is down", 0), Step::Wait(10));
    assert_eq!(after("MOVED 3999 127.0.0.1:6381", 16), Step::Fail);
    for message in [
        "ERR no",
        "MOVED",
        "MOVED x a:1",
        "MOVED 16384 a:1",
        "MOVED 1",
        "MOVED 1 a",
        "MOVED 1 a:x",
        "ASK 1 a:70000",
        "ASK 1 ?:1",
    ] {
        assert_eq!(after(message, 0), Step::Fail, "{message}");
    }
}
