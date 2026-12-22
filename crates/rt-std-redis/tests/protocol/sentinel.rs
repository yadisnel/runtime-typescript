//! The search of a master.

use std::cell::RefCell;

use rt_std_redis::cluster::Node;
use rt_std_redis::resp3::Value;
use rt_std_redis::sentinel::{Error, master, switched};

use crate::{node, run, text};

fn pair(host: &str, port: &str) -> Value {
    Value::Array(vec![text(host), text(port)])
}

/// Searches with the replies of each host. One without a reply is not reached.
fn search(sentinels: &mut [Node], replies: &[(&str, Value)]) -> (Result<Node, Error>, Vec<String>) {
    let log = RefCell::new(Vec::new());
    let found = run(master(sentinels, "main", async |node, command| {
        let command: Vec<String> = command.iter().map(|arg| String::from_utf8_lossy(arg).into_owned()).collect();
        log.borrow_mut().push(format!("{} {}", node.host, command.join(" ")));
        let reply = replies.iter().find(|(host, _)| *host == node.host);
        reply.map(|(_, reply)| reply.clone()).ok_or_else(|| format!("{} is down", node.host))
    }));
    (found, log.into_inner())
}

#[test]
fn the_first_sentinel_that_knows_a_real_master_goes_first() {
    let mut sentinels = [node("s1", 1), node("s2", 1), node("s3", 1), node("s4", 1)];
    let role = |role: &str| Value::Array(vec![text(role), Value::Integer(1)]);
    let replies = [("s2", Value::Null), ("s3", pair("m", "6379")), ("m", role("master"))];
    let (found, log) = search(&mut sentinels, &replies);
    assert_eq!(found, Ok(node("m", 6379)));
    let ask = "SENTINEL GET-MASTER-ADDR-BY-NAME main";
    assert_eq!(log, [format!("s1 {ask}"), format!("s2 {ask}"), format!("s3 {ask}"), "m ROLE".into()]);
    assert_eq!(sentinels.map(|node| node.host), ["s3", "s1", "s2", "s4"]);
}

#[test]
fn without_a_master_the_error_says_what_is_wrong() {
    let mut sentinels = [node("s1", 1), node("s2", 1)];
    let role = Value::Array(vec![text("slave")]);
    let old = [("s1", pair("m", "1")), ("s2", Value::Null), ("m", role)];
    assert_eq!(search(&mut sentinels, &old).0, Err(Error::NotMaster(node("m", 1))));
    let gone = [("s2", pair("m", "1"))];
    assert_eq!(search(&mut sentinels, &gone).0, Err(Error::NotMaster(node("m", 1))));
    for wrong in [Value::Null, pair("m", "x"), Value::Array(vec![]), Value::Array(vec![Value::Null, text("1")])] {
        assert_eq!(search(&mut sentinels, &[("s1", wrong)]).0, Err(Error::UnknownName));
    }
    assert_eq!(search(&mut sentinels, &[]).0, Err(Error::Connection("s2 is down".into())));
    assert_eq!(search(&mut [], &[]).0, Err(Error::Connection("there are none".into())));
    let texts = [Error::Connection("x".into()), Error::UnknownName, Error::NotMaster(node("m", 1))];
    assert_eq!(
        texts.map(|error| error.to_string()),
        ["no Sentinel was reached: x", "no Sentinel knows the name of the master", "m:1 is not a master",]
    );
}

#[test]
fn a_message_of_a_sentinel_has_the_new_address() {
    assert_eq!(switched("main 10.0.0.1 6379 10.0.0.2 6380", "main"), Some(node("10.0.0.2", 6380)));
    for message in ["other 10.0.0.1 6379 10.0.0.2 6380", "main 10.0.0.1 6379", "main a 1 b x", ""] {
        assert_eq!(switched(message, "main"), None, "{message}");
    }
}
