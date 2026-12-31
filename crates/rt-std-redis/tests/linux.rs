//! The client on a core of the engine, where a task reads each connection: what a program that stops waiting leaves
//! behind, and the messages of the channels.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

#[path = "client/server.rs"]
mod server;

use std::collections::BTreeSet;
use std::future::poll_fn;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use rt_runtime::{CoreId, Runtime};
use rt_std_net::link::sleep;
use rt_std_redis::client::{Client, Options, Place, Servers};
use rt_std_redis::cluster::Node;
use rt_std_redis::connection::Command;
use rt_std_redis::error::Error;
use rt_std_redis::resp3::Value;
use rt_std_redis::subscriptions::Topic;
use server::{Server, serve};

/// Long enough for this program to answer itself.
const WAIT: Duration = Duration::from_millis(200);

fn client(server: &Server) -> Client {
    let place = Place::Tcp(Node { host: "127.0.0.1".to_owned(), port: server.port });
    Client::new(Options {
        servers: Servers::One(place),
        tls: None,
        username: None,
        password: None,
        database: 0,
        pool: 1,
    })
}

fn command(text: &str) -> Command {
    text.split(' ').map(|word| word.as_bytes().to_vec()).collect()
}

/// Gives an operation some time, and says whether it ended.
async fn for_a_while<T>(operation: impl Future<Output = T>) -> Option<T> {
    let (mut operation, mut end) = (pin!(operation), pin!(sleep(WAIT)));
    poll_fn(|context| match operation.as_mut().poll(context) {
        Poll::Ready(given) => Poll::Ready(Some(given)),
        Poll::Pending => end.as_mut().poll(context).map(|()| None),
    })
    .await
}

/// Two operations at once.
async fn both<A, B>(first: impl Future<Output = A>, second: impl Future<Output = B>) -> (A, B) {
    let (mut first, mut second) = (pin!(first), pin!(second));
    let (mut one, mut two) = (None, None);
    poll_fn(|context| {
        if one.is_none()
            && let Poll::Ready(given) = first.as_mut().poll(context)
        {
            one = Some(given);
        }
        if two.is_none()
            && let Poll::Ready(given) = second.as_mut().poll(context)
        {
            two = Some(given);
        }
        if one.is_some() && two.is_some() { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
    (one.expect("the first ended"), two.expect("the second ended"))
}

/// A login that nobody waits for any more closes its connection, and so does a wait in the server and a watch.
async fn check_what_is_left() {
    let silent = serve(|_| " ".to_owned());
    let waits = client(&silent);
    assert_eq!(for_a_while(waits.run(command("PING"))).await, None, "the server says nothing");
    sleep(WAIT).await;
    assert_eq!(silent.lines(1), ["HELLO 3"]);
    silent.ends();

    let busy = serve(|line| if line == "HELLO 3" { "+OK\r\n" } else { " " }.to_owned());
    let waits = client(&busy);
    assert_eq!(for_a_while(waits.run(command("BLPOP a 0"))).await, None, "nobody pushes");
    sleep(WAIT).await;
    assert_eq!(busy.lines(2), ["HELLO 3", "BLPOP a 0"]);
    busy.ends();
    assert!(for_a_while(waits.hold(vec![b"k".to_vec()])).await.is_none(), "the server does not confirm");
    sleep(WAIT).await;
    assert_eq!(busy.lines(2), ["HELLO 3", "WATCH k"]);
    busy.ends();
}

fn topic(name: &str) -> BTreeSet<Topic> {
    BTreeSet::from([(false, name.to_owned())])
}

/// Every subscriber of a channel that the server refuses knows it, and one that leaves early is not kept.
async fn check_subscriptions() {
    let server = serve(|line| {
        match line {
            "HELLO 3" => "+OK\r\n",
            "subscribe secret" => "-NOPERM no permissions to access a channel\r\n",
            "subscribe late" => " ",
            "subscribe news" => {
                ">3\r\n+subscribe\r\n+news\r\n:1\r\n>3\r\n+message\r\n+news\r\n+one\r\n>3\r\n+message\r\n+other\r\n+x\r\n"
            }
            _ => ">3\r\n+unsubscribe\r\n+late\r\n:0\r\n",
        }
        .to_owned()
    });
    let hears = client(&server);
    let (first, second) = both(hears.subscribe(topic("secret")), async {
        // The first one has asked, and nobody has answered.
        let id = hears.subscribe(topic("secret")).await?;
        hears.next_message(id).await
    })
    .await;
    assert_eq!(first.expect_err("no permission").code(), "ERR_REDIS_REPLY");
    assert_eq!(second.expect_err("no permission either").code(), "ERR_REDIS_REPLY");

    let id = hears.subscribe(topic("news")).await.expect("a subscription");
    let message = hears.next_message(id).await.expect("no error").expect("a message");
    assert_eq!((message.channel.as_str(), message.data.as_slice()), ("news", b"one".as_slice()));
    assert!(for_a_while(hears.next_message(id)).await.is_none(), "nobody hears the other channel");

    assert!(for_a_while(hears.subscribe(topic("late"))).await.is_none(), "the server does not confirm");
    sleep(WAIT).await;
    let asked = ["HELLO 3", "subscribe secret", "subscribe news", "subscribe late", "unsubscribe late"];
    assert_eq!(server.lines(5), asked);
    hears.close();
    assert_eq!(hears.next_message(id).await, Err(Error::Closed));
}

/// Who waits while another command connects gets the same error, and does not try again on its own.
async fn check_turns() {
    let server = serve(|_| "-ERR not now\r\n".to_owned());
    let refused = client(&server);
    let (first, second) = both(refused.run(command("PING")), refused.run(command("PING"))).await;
    assert_eq!(first, second);
    assert_eq!(first.expect_err("the server refuses").to_string(), "ERR not now");
    sleep(WAIT).await;
    assert_eq!(server.lines(1), ["HELLO 3"], "one connection for both");
    server.ends();

    let server = serve(|line| if line == "HELLO 3" { "+OK\r\n" } else { "+PONG\r\n" }.to_owned());
    let shared = client(&server);
    let (first, second) = both(shared.run(command("PING")), shared.run(command("PING"))).await;
    assert_eq!((first, second), (Ok(Value::Text(b"PONG".to_vec())), Ok(Value::Text(b"PONG".to_vec()))));
    assert_eq!(server.lines(3), ["HELLO 3", "PING", "PING"]);
}

pub(crate) fn main() {
    let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build");
    std::process::exit(runtime.run(|_: CoreId| async {
        check_what_is_left().await;
        check_subscriptions().await;
        check_turns().await;
        // As the end of a core does, while there is a reactor.
        (rt_std_redis::calls::MODULE.stop)();
        0
    }));
}
