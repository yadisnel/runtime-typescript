//! The resolver over the sockets of the engine, on each of its backends. One engine per process: each backend runs this
//! program again with `RT_NET_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

#[path = "calls/mod.rs"]
mod checks;
#[path = "calls/ends.rs"]
mod ends;
#[path = "dns/server.rs"]
mod server;

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::process::Command;
use std::time::{Duration, Instant};

use rt_runtime::{Backend, CoreId, Runtime};
use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::dns::message::{Data, Type};
use rt_std_net::dns::system::{Network, SystemResolver};
use rt_std_net::dns::{Error, Family, Resolver, Transport};
use rt_std_net::link::{Limit, Link};
use server::{Reaction, Server, address, alias, pointer, text};

const CASE_VAR: &str = "RT_NET_CASE";
const WAIT: Duration = Duration::from_millis(200);

fn resolver(server: SocketAddr) -> Resolver<Network> {
    Resolver::new(Network, Config { servers: vec![server], timeout: WAIT, ..Config::default() }, Hosts::default())
}

async fn check() {
    let server = Server::start();
    server.on("bank.example", 1, Reaction::Attacked(vec![address("bank.example", 5, "192.0.2.4")]));
    server.on("long.example", 16, Reaction::Answer(0, vec![text("long.example", 4)]));
    server.on("silent.example", 1, Reaction::Silence);
    let resolver = resolver(server.place);
    let found = resolver.lookup("bank.example", Some(Family::V4)).await;
    assert_eq!(found, Ok(vec!["192.0.2.4".parse().expect("an address")]), "the false responses do not count");
    let long = resolver.resolve("long.example", Type::Txt).await.expect("an answer");
    assert_eq!(long.records, [Data::Text(vec![vec![b'x'; 200]; 4])]);
    assert_eq!(server.asked(), ["udp bank.example 1", "udp long.example 16", "tcp long.example 16"]);

    server.on("other.example", 1, Reaction::Answer(0, vec![alias("other.example", "bank.example")]));
    server.on("4.2.0.192.in-addr.arpa", 12, Reaction::Answer(0, vec![pointer("4.2.0.192.in-addr.arpa", "a.example")]));
    server.on("none.example", 1, Reaction::Absent(3, 60));
    assert_eq!(resolver.lookup("other.example", Some(Family::V4)).await, found);
    let names = resolver.reverse("192.0.2.4".parse().expect("an address")).await.expect("its names");
    assert_eq!(names[0].to_string(), "a.example");
    assert_eq!(resolver.resolve("none.example", Type::A).await, Err(Error::NotFound("none.example".into())));

    let start = Instant::now();
    let silent = resolver.resolve("silent.example", Type::A).await;
    assert_eq!(silent, Err(Error::NoServer("silent.example".into())));
    assert!(start.elapsed() >= WAIT * 2, "two attempts");

    // A query that nobody waits for any more goes on until its limit, and its socket lives as long.
    drop(Box::pin(Network.udp(server.place, b"never sent", WAIT)));
    let mut left = Box::pin(resolver.resolve("silent.example", Type::Aaaa));
    std::future::poll_fn(|context| {
        let _ = left.as_mut().poll(context);
        std::task::Poll::Ready(())
    })
    .await;
    drop(left);
    assert!(resolver.resolve("silent.example", Type::A).await.is_err());

    let system = SystemResolver::open().await.expect("the files of the machine");
    let local = system.lookup("localhost").await.expect("its addresses");
    assert!(local.iter().all(IpAddr::is_loopback) && !local.is_empty());
}

/// The calls of the program, on the sockets of the engine.
async fn check_calls() {
    let folder = std::env::temp_dir().join(format!("rt-net-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("a new folder");
    checks::check_tcp().await;
    checks::check_unix(&folder).await;
    checks::check_udp().await;
    checks::check_names().await;
    let parties = checks::secured::Parties::new();
    let (port, given) = std::sync::mpsc::channel();
    let mut served = std::pin::pin!(checks::secured::serve_side(&parties, port));
    // The server listens before it waits for the first time.
    let first = std::future::poll_fn(|context| std::task::Poll::Ready(served.as_mut().poll(context))).await;
    assert!(first.is_pending(), "nobody has connected yet");
    let mut asking = std::pin::pin!(checks::secured::ask_side(&parties, given.recv().expect("a port")));
    let mut done = (false, false);
    std::future::poll_fn(|context| {
        done.0 = done.0 || served.as_mut().poll(context).is_ready();
        done.1 = done.1 || asking.as_mut().poll(context).is_ready();
        if done == (true, true) { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
    .await;
    std::fs::remove_dir(&folder).expect("an empty folder");
}

/// A connection that waits for its next use tells what came in the meantime, and what comes later is for the next read.
async fn check_unasked() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("its address").port();
    let link = Link::connect("127.0.0.1", port, Limit::after(None), None).await.expect("a connection");
    let (mut server, _) = listener.accept().expect("a client");
    assert!(!link.has_unasked().await, "nothing came");
    server.write_all(b"one").expect("a client that reads");
    assert_eq!(link.read().await, Ok(b"one".to_vec()));
    assert!(!link.has_unasked().await, "what came had its read");
    server.write_all(b"two").expect("a client that reads");
    rt_std_net::link::sleep(WAIT).await;
    assert!(link.has_unasked().await, "nobody asked for it");
    assert_eq!(link.glance().await, None, "it does not wait");
    server.write_all(b"three").expect("a client that reads");
    rt_std_net::link::sleep(WAIT).await;
    assert_eq!(link.glance().await, Some(Ok(b"three".to_vec())));
    drop(server);
    rt_std_net::link::sleep(WAIT).await;
    assert!(!link.has_unasked().await, "the end is for the next read");
    link.close().await;
}

fn run_case(name: &str) -> i32 {
    let backend = Backend::ALL.into_iter().find(|backend| backend.name() == name).expect("a backend");
    let runtime =
        Runtime::builder().cores(1).memory_per_core(256 << 20).reactor_backend(backend).build().expect("build");
    runtime.run(|_: CoreId| async {
        check().await;
        check_unasked().await;
        Box::pin(check_calls()).await;
        Box::pin(ends::check_ends()).await;
        checks::secured::check_options(&checks::secured::Parties::new()).await;
        // As the end of a core does, while there is a reactor.
        (rt_std_net::calls::MODULE.stop)();
        0
    })
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let mut failures = Vec::new();
    for backend in Backend::ALL {
        let output = Command::new(&exe).env(CASE_VAR, backend.name()).output().expect("the case runs");
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr).into_owned();
            failures.push(format!("{}: {}, {error}", backend.name(), output.status));
        }
    }
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:#?}");
        1
    }
}

pub(crate) fn main() {
    std::process::exit(std::env::var(CASE_VAR).map_or_else(|_| run_all(), |name| run_case(&name)));
}
