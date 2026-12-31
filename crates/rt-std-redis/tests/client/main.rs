//! The client against servers of this program, without the engine: every operation waits for the system.

mod server;

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use rt_abi::calls::Answer;
use rt_std_redis::answer::put_replies;
use rt_std_redis::client::{Client, Options, Place, Servers};
use rt_std_redis::cluster::Node;
use rt_std_redis::connection::Command;
use rt_std_redis::error::Error;
use rt_std_redis::resp3::{ServerError, Value};

use server::{Server, serve};

/// Runs a future that never waits.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn command(text: &str) -> Command {
    text.split(' ').map(|word| word.as_bytes().to_vec()).collect()
}

fn text(value: &str) -> Value {
    Value::Text(value.as_bytes().to_vec())
}

fn node(port: u16) -> Node {
    Node { host: "127.0.0.1".to_owned(), port }
}

fn options(servers: Servers) -> Options {
    Options { servers, tls: None, username: None, password: None, database: 0, pool: 2 }
}

fn client(server: &Server) -> Client {
    Client::new(options(Servers::One(Place::Tcp(node(server.port)))))
}

#[test]
fn a_command_logs_in_once_and_gets_its_reply() {
    let server = serve(|line| match line {
        "GET a" => "$1\r\n1\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let place = Place::Tcp(node(server.port));
    let password = Some("secret".to_owned());
    let client = Client::new(Options { password, database: 3, ..options(Servers::One(place)) });
    assert_eq!(run(client.run(command("GET a"))), Ok(text("1")));
    assert_eq!(run(client.run(command("GET a"))), Ok(text("1")));
    client.close();
    assert_eq!(server.lines(4), ["HELLO 3 AUTH default secret", "SELECT 3", "GET a", "GET a"]);
    assert_eq!(run(client.run(command("GET a"))), Err(Error::Closed));
}

#[test]
fn an_error_of_the_server_has_its_words() {
    let server = serve(|line| match line {
        "HELLO 3" => "+OK\r\n".to_owned(),
        "PING" => "+PONG\r\n".to_owned(),
        _ => "-WRONGTYPE no\r\n".to_owned(),
    });
    let client = client(&server);
    let error = run(client.run(command("INCR a"))).expect_err("an error");
    assert_eq!((error.code(), error.to_string().as_str()), ("ERR_REDIS_REPLY", "WRONGTYPE no"));
    let replies = run(client.pipeline(vec![command("INCR a"), command("PING")]));
    let [Err(first), Ok(second)] = replies.as_slice() else { panic!("two replies: {replies:?}") };
    assert_eq!((first.to_string().as_str(), second), ("WRONGTYPE no", &text("PONG")));
}

#[test]
fn a_command_that_changes_the_connection_does_not_leave() {
    let client = Client::new(options(Servers::One(Place::Tcp(node(1)))));
    for name in ["select 1", "MULTI", "WATCH a", "SUBSCRIBE a", "client reply off", "CLIENT TRACKING on"] {
        let error = run(client.run(command(name))).expect_err(name);
        assert_eq!(error.code(), "ERR_REDIS_COMMAND");
    }
}

#[test]
fn a_connection_that_watches_does_not_change_either() {
    let server = serve(|line| match line {
        "GET a" => "$1\r\n1\r\n".to_owned(),
        "INCR a" => "-ERR no\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let held = run(client(&server).hold(vec![b"k".to_vec()])).expect("a connection that watches");
    assert_eq!(run(held.one(command("SELECT 1"))).expect_err("refused").code(), "ERR_REDIS_COMMAND");
    let transaction = run(held.transaction(vec![command("GET a"), command("UNWATCH")]));
    assert_eq!(transaction.expect_err("refused").code(), "ERR_REDIS_COMMAND");
    let replies = run(held.pipeline(vec![command("GET a"), command("UNWATCH"), command("INCR a")]));
    let codes: Vec<Result<&Value, &str>> = replies.iter().map(|reply| reply.as_ref().map_err(Error::code)).collect();
    assert_eq!(codes, [Ok(&text("1")), Err("ERR_REDIS_COMMAND"), Err("ERR_REDIS_REPLY")]);
    drop(held);
    assert_eq!(server.lines(4), ["HELLO 3", "WATCH k", "GET a", "INCR a"]);
    server.ends();
}

#[test]
fn an_error_among_several_replies_has_its_code() {
    let error = ServerError { code: "WRONGTYPE".to_owned(), message: "WRONGTYPE no".to_owned() };
    let mut answer = Answer::default();
    let inner = Value::Array(vec![Value::Integer(7), Value::Error(error)]);
    put_replies(&mut answer, vec![Ok(inner), Err(Error::Refused("SELECT".to_owned()))], false);
    assert_eq!(answer.numbers, [6, 2, 6, 2, 2, 7, 8, 8], "a list of a list with 7 and an error, and an error");
    let refused = "SELECT changes the connection, which other commands use";
    assert_eq!(answer.texts, ["WRONGTYPE no", "ERR_REDIS_REPLY", "WRONGTYPE no", refused, "ERR_REDIS_COMMAND", ""]);
}

#[test]
fn a_connection_that_the_server_closed_is_not_used_again() {
    let server = serve(|line| match line {
        "GET last" => String::new(),
        "GET a" => "$1\r\n1\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let client = client(&server);
    let error = run(client.run(command("GET last"))).expect_err("the server may have run it");
    assert_eq!(error.code(), "ECONNRESET");
    assert_eq!(run(client.run(command("GET a"))), Ok(text("1")));
    assert_eq!(server.lines(4), ["HELLO 3", "GET last", "HELLO 3", "GET a"]);
}

#[test]
fn a_transaction_gives_its_replies_or_nothing() {
    let server = serve(|line| match line {
        "EXEC" => "*2\r\n:1\r\n-ERR no\r\n".to_owned(),
        "MULTI" | "HELLO 3" | "WATCH k" => "+OK\r\n".to_owned(),
        "BAD" => "-ERR unknown command\r\n".to_owned(),
        _ => "+QUEUED\r\n".to_owned(),
    });
    let client = client(&server);
    let ended = run(client.transaction(vec![command("INCR a"), command("INCR b")]));
    let Ok(Some(replies)) = ended else { panic!("the replies: {ended:?}") };
    assert_eq!(replies[0], Value::Integer(1));
    let refused = run(client.transaction(vec![command("BAD")])).expect_err("a wrong command");
    assert_eq!(refused.to_string(), "ERR unknown command");
    let held = run(client.hold(vec![b"k".to_vec()])).expect("a connection that watches");
    held.close();
    let changed = serve(|line| if line == "EXEC" { "_\r\n".to_owned() } else { "+OK\r\n".to_owned() });
    assert_eq!(run(self::client(&changed).transaction(vec![command("INCR a")])), Ok(None));
}

#[test]
fn a_script_goes_with_its_source_only_when_the_server_does_not_have_it() {
    let digest = "e0e1f9fabfc9d4800c877a703b823ac0578ff8db";
    let server = serve(|line| match line.split(' ').next() {
        Some("EVALSHA") => "-NOSCRIPT No matching script\r\n".to_owned(),
        Some("EVAL") => ":1\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let eval = vec![b"EVAL".to_vec(), b"return 1".to_vec(), b"0".to_vec()];
    assert_eq!(run(client(&server).script(eval)), Ok(Value::Integer(1)));
    assert_eq!(server.lines(3), ["HELLO 3".to_owned(), format!("EVALSHA {digest} 0"), "EVAL return 1 0".to_owned()]);
}

#[test]
fn a_cluster_sends_each_key_to_its_node() {
    let second = serve(|line| if line == "GET foo" { "$1\r\n2\r\n".to_owned() } else { "+OK\r\n".to_owned() });
    let port = second.port;
    let first = serve(move |line| match line {
        // The slot of `foo` is 12182.
        "GET foo" => format!("-MOVED 12182 127.0.0.1:{port}\r\n"),
        "GET bar" => "$1\r\n1\r\n".to_owned(),
        "CLUSTER SLOTS" => "*1\r\n*3\r\n:0\r\n:16383\r\n*2\r\n$0\r\n\r\n:PORT\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let client = Client::new(options(Servers::Cluster(node(first.port))));
    assert_eq!(run(client.run(command("GET foo"))), Ok(text("2")));
    assert_eq!(run(client.run(command("GET foo"))), Ok(text("2")), "the slot is known now");
    assert_eq!(run(client.run(command("GET bar"))), Ok(text("1")));
    assert_eq!(first.lines(4), ["HELLO 3", "CLUSTER SLOTS", "GET foo", "GET bar"]);
    assert_eq!(second.lines(3), ["HELLO 3", "GET foo", "GET foo"]);
}

#[test]
fn the_sentinels_say_which_server_is_the_master() {
    let master = serve(|line| match line {
        "ROLE" => "*3\r\n$6\r\nmaster\r\n:0\r\n*0\r\n".to_owned(),
        "GET a" => "$1\r\n1\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let port = master.port.to_string();
    let sentinel = serve(move |line| match line {
        "HELLO 3" => "+OK\r\n".to_owned(),
        _ => format!("*2\r\n$9\r\n127.0.0.1\r\n${}\r\n{port}\r\n", port.len()),
    });
    let servers = Servers::Sentinel("main".to_owned(), vec![node(1), node(sentinel.port)]);
    let client = Client::new(options(servers));
    assert_eq!(run(client.run(command("GET a"))), Ok(text("1")));
    let unknown = Client::new(options(Servers::Sentinel("main".to_owned(), vec![node(1)])));
    assert_eq!(run(unknown.run(command("GET a"))).expect_err("nobody answers").code(), "ERR_REDIS_NO_MASTER");
}

/// The answer of a Sentinel or of `ROLE` with these words.
fn words(words: &[&str]) -> String {
    let each: Vec<String> = words.iter().map(|word| format!("${}\r\n{word}\r\n", word.len())).collect();
    format!("*{}\r\n{}", words.len(), each.concat())
}

#[test]
fn only_the_master_gets_the_credentials() {
    let master = serve(|line| if line == "ROLE" { words(&["master"]) } else { "+OK\r\n".to_owned() });
    let port = master.port.to_string();
    let sentinel =
        serve(move |line| if line == "HELLO 3" { "+OK\r\n".to_owned() } else { words(&["127.0.0.1", &port]) });
    let servers = Servers::Sentinel("main".to_owned(), vec![node(sentinel.port)]);
    let client = Client::new(Options { password: Some("secret".to_owned()), ..options(servers) });
    assert_eq!(run(client.run(command("PING"))), Ok(text("OK")));
    assert_eq!(sentinel.lines(2), ["HELLO 3", "SENTINEL GET-MASTER-ADDR-BY-NAME main"]);
    let login = "HELLO 3 AUTH default secret";
    assert_eq!(master.lines(4), [login, "ROLE", login, "PING"]);
}

#[test]
fn a_command_that_the_old_master_refuses_goes_to_the_new_one() {
    let new = serve(|line| if line == "ROLE" { words(&["master"]) } else { "+OK\r\n".to_owned() });
    let old = serve(|line| match line {
        "ROLE" => words(&["master"]),
        "SET a 1" => "-READONLY You can't write against a read only replica.\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    // The first answer is late, then one that nobody listens at, and then the good one.
    let ports = [old.port, 1, new.port].map(|port| port.to_string());
    let asked = Arc::new(AtomicUsize::new(0));
    let sentinel = serve(move |line| match line {
        "HELLO 3" => "+OK\r\n".to_owned(),
        _ => words(&["127.0.0.1", &ports[asked.fetch_add(1, Ordering::Relaxed).min(2)]]),
    });
    let client = Client::new(options(Servers::Sentinel("main".to_owned(), vec![node(sentinel.port)])));
    assert_eq!(run(client.run(command("SET a 1"))), Ok(text("OK")));
    assert_eq!(old.lines(4), ["HELLO 3", "ROLE", "HELLO 3", "SET a 1"]);
    assert_eq!(new.lines(4), ["HELLO 3", "ROLE", "HELLO 3", "SET a 1"]);
}

#[test]
fn a_cluster_that_changes_is_asked_for_its_slots_again() {
    let second = serve(|_| "+OK\r\n".to_owned());
    let ports = [1, second.port];
    let asked = Arc::new(AtomicUsize::new(0));
    let first = serve(move |line| {
        if line == "HELLO 3" {
            return "+OK\r\n".to_owned();
        }
        let port = ports[asked.fetch_add(1, Ordering::Relaxed).min(1)];
        format!("*1\r\n*3\r\n:0\r\n:16383\r\n*2\r\n$9\r\n127.0.0.1\r\n:{port}\r\n")
    });
    let client = Client::new(options(Servers::Cluster(node(first.port))));
    // Nobody listens at the first port. A command without a key goes to a node that has slots.
    assert_eq!(run(client.run(command("PING"))), Ok(text("OK")));
    assert_eq!(first.lines(3), ["HELLO 3", "CLUSTER SLOTS", "CLUSTER SLOTS"]);
    assert_eq!(second.lines(2), ["HELLO 3", "PING"]);
}

#[test]
fn a_cluster_that_has_just_started_gets_its_slots_later() {
    let asked = Arc::new(AtomicUsize::new(0));
    let server = serve(move |line| match line {
        "HELLO 3" => "+OK\r\n".to_owned(),
        "CLUSTER SLOTS" if asked.fetch_add(1, Ordering::Relaxed) == 0 => "*0\r\n".to_owned(),
        "CLUSTER SLOTS" => "*1\r\n*3\r\n:0\r\n:16383\r\n*2\r\n$0\r\n\r\n:PORT\r\n".to_owned(),
        _ => "$1\r\n1\r\n".to_owned(),
    });
    let client = Client::new(options(Servers::Cluster(node(server.port))));
    assert_eq!(run(client.run(command("GET a"))), Ok(text("1")));
    assert_eq!(server.lines(4), ["HELLO 3", "CLUSTER SLOTS", "CLUSTER SLOTS", "GET a"]);
}

#[test]
fn a_password_that_the_master_does_not_take_is_the_error() {
    let master = serve(|_| "-WRONGPASS invalid username-password pair\r\n".to_owned());
    let port = master.port.to_string();
    let sentinel =
        serve(move |line| if line == "HELLO 3" { "+OK\r\n".to_owned() } else { words(&["127.0.0.1", &port]) });
    let servers = Servers::Sentinel("main".to_owned(), vec![node(sentinel.port)]);
    let client = Client::new(Options { password: Some("wrong".to_owned()), ..options(servers) });
    let error = run(client.run(command("GET a"))).expect_err("a wrong password");
    assert_eq!(
        (error.code(), error.to_string().as_str()),
        ("ERR_REDIS_REPLY", "WRONGPASS invalid username-password pair")
    );
    assert_eq!(master.lines(1), ["HELLO 3 AUTH default wrong"]);
}

#[test]
fn a_watch_follows_its_key_to_the_other_node() {
    let second = serve(|_| "+OK\r\n".to_owned());
    let port = second.port;
    let first = serve(move |line| match line {
        "WATCH foo" => format!("-MOVED 12182 127.0.0.1:{port}\r\n"),
        "WATCH bar" => "-ERR no\r\n".to_owned(),
        "CLUSTER SLOTS" => "*1\r\n*3\r\n:0\r\n:16383\r\n*2\r\n$0\r\n\r\n:PORT\r\n".to_owned(),
        _ => "+OK\r\n".to_owned(),
    });
    let client = Client::new(options(Servers::Cluster(node(first.port))));
    run(client.hold(vec![b"foo".to_vec()])).expect("a connection that watches").close();
    assert_eq!(second.lines(2), ["HELLO 3", "WATCH foo"]);
    let refused = run(client.hold(vec![b"bar".to_vec()])).err().expect("an error of the server");
    assert_eq!(refused.to_string(), "ERR no");
}
