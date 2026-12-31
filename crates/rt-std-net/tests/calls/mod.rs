//! What the program asks of the crate, call by call. The same checks run on the sockets of the system and on the engine.

pub mod secured;

use std::path::Path;

use rt_abi::calls::{Answer, Asked, Buffer, Ended};
use rt_std_net::calls::{MODULE, Operation, serve};

/// A number that the program did not give.
pub const NONE: i64 = -1;
pub const LOCAL: &str = "127.0.0.1";

pub fn asked(operation: Operation, numbers: &[i64], texts: &[&str], data: &[u8]) -> Asked {
    Asked {
        id: 0,
        operation: operation as i64,
        numbers: numbers.to_vec(),
        texts: texts.iter().map(ToString::to_string).collect(),
        bytes: vec![data.to_vec()],
    }
}

pub fn now(operation: Operation, numbers: &[i64], texts: &[&str]) -> Ended {
    (MODULE.now)(asked(operation, numbers, texts, b""))
}

pub async fn waited(operation: Operation, numbers: &[i64], texts: &[&str]) -> Ended {
    serve(asked(operation, numbers, texts, b"")).await
}

/// The code and the system call of a call that failed.
pub fn failure(ended: Ended) -> (String, String) {
    let texts = ended.expect_err("a failure").texts;
    (texts[1].clone(), texts[2].clone())
}

pub fn error(code: &str, syscall: &str) -> (String, String) {
    (code.to_owned(), syscall.to_owned())
}

fn data(mut answer: Answer) -> Vec<u8> {
    match answer.bytes.swap_remove(0) {
        Buffer::Outside(data) => data,
        Buffer::Array(_) => panic!("bytes of the heap"),
    }
}

async fn read(stream: i64) -> Vec<u8> {
    data(waited(Operation::Read, &[stream], &[]).await.expect("bytes"))
}

/// Reads until there are `length` bytes: they may come in several parts.
async fn read_exactly(stream: i64, length: usize) -> Vec<u8> {
    let mut all = Vec::new();
    while all.len() < length {
        let part = read(stream).await;
        assert!(!part.is_empty(), "the end after {} bytes", all.len());
        all.extend(part);
    }
    all
}

async fn write(stream: i64, data: &[u8]) {
    serve(asked(Operation::Write, &[stream], &[], data)).await.expect("written");
}

/// What each side sends arrives whole and in order, and each side sees the end of the other.
async fn talk(client: i64, server: i64) {
    write(client, b"one ").await;
    write(client, b"two").await;
    assert_eq!(read_exactly(server, 7).await, b"one two");
    write(server, b"three").await;
    assert_eq!(read_exactly(client, 5).await, b"three");
    now(Operation::Shutdown, &[client, 1], &[]).expect("no more writes");
    assert_eq!((read(server).await, read(server).await), (vec![], vec![]));
    write(server, b"last").await;
    waited(Operation::Close, &[server], &[]).await.expect("closed");
    assert_eq!(read_exactly(client, 4).await, b"last");
    assert_eq!(read(client).await, b"");
    for _ in 0..2 {
        waited(Operation::Close, &[client], &[]).await.expect("closing twice does nothing");
    }
    assert_eq!(failure(waited(Operation::Read, &[client], &[]).await), error("EBADF", "read"));
    assert_eq!(failure(now(Operation::SetNoDelay, &[client, 1], &[])), error("EBADF", "setsockopt"));
}

/// Connections over TCP.
pub async fn check_tcp() {
    let listener = now(Operation::Listen, &[0, NONE, 1], &[LOCAL]).expect("a listener");
    let (id, port) = (listener.numbers[0], listener.numbers[1]);
    assert_eq!((listener.numbers[2], listener.texts[0].as_str()), (4, LOCAL));
    let connected = waited(Operation::Connect, &[port, 5_000_000_000, 1, NONE], &["localhost", ""]).await;
    let client = connected.expect("a connection");
    let server = waited(Operation::Accept, &[id], &[]).await.expect("the other side");
    assert_eq!((client.numbers[3], client.texts[1].as_str()), (port, LOCAL), "where it is connected");
    assert_eq!((client.numbers[1], &client.texts[0]), (server.numbers[3], &server.texts[1]), "the same place");
    talk(client.numbers[0], server.numbers[0]).await;

    now(Operation::CloseListener, &[id], &[]).expect("closed");
    assert_eq!(failure(waited(Operation::Accept, &[id], &[]).await), error("EBADF", "accept"));
    let hurried = waited(Operation::Connect, &[port, 0, 1, NONE], &[LOCAL, ""]).await;
    assert_eq!(failure(hurried), error("ETIMEDOUT", "connect"));
    let refused = waited(Operation::Connect, &[port, NONE, 1, NONE], &[LOCAL, ""]).await;
    assert_eq!(failure(refused), error("ECONNREFUSED", "connect"));
    let unknown = waited(Operation::Connect, &[80, NONE, 1, NONE], &["a name", ""]).await;
    assert_eq!(failure(unknown), error("ERR_DNS_NOTFOUND", "getaddrinfo"));
    assert_eq!(failure(now(Operation::Listen, &[0, NONE, 0], &["a name"])), error("EADDRNOTAVAIL", "listen"));
}

/// Connections in the Unix domain, with their file in `folder`.
pub async fn check_unix(folder: &Path) {
    let file = folder.join("socket");
    let path = file.to_str().expect("a text");
    let listener = now(Operation::ListenUnix, &[], &[path]).expect("a listener");
    assert_eq!((&listener.numbers[1..], listener.texts[0].as_str()), (&[0, 0][..], path));
    assert_eq!(failure(now(Operation::ListenUnix, &[], &[path])), error("EADDRINUSE", "listen"));
    let client = waited(Operation::ConnectUnix, &[], &[path]).await.expect("a connection");
    let server = waited(Operation::Accept, &[listener.numbers[0]], &[]).await.expect("the other side");
    assert_eq!((client.texts[0].as_str(), client.texts[1].as_str()), ("", path));
    talk(client.numbers[0], server.numbers[0]).await;
    now(Operation::CloseListener, &[listener.numbers[0]], &[]).expect("closed");
    assert!(!file.exists(), "a closed listener has no file");
    assert_eq!(failure(waited(Operation::ConnectUnix, &[], &[path]).await), error("ENOENT", "connect"));
    let long = folder.join("a".repeat(120));
    for (path, code) in [(long.to_str().expect("a text"), "ENAMETOOLONG"), ("", "EINVAL"), ("a\0b", "EINVAL")] {
        assert_eq!(failure(now(Operation::ListenUnix, &[], &[path])), error(code, "listen"));
        assert_eq!(failure(waited(Operation::ConnectUnix, &[], &[path]).await), error(code, "connect"));
    }
}

/// Datagrams.
pub async fn check_udp() {
    let bind = || now(Operation::Bind, &[0, 0, 0], &[LOCAL]).expect("a socket").numbers;
    let (one, other) = (bind(), bind());
    let send = async |from: i64, to: i64, data: &[u8]| {
        serve(asked(Operation::Send, &[from, to], &[LOCAL], data)).await.expect("sent");
    };
    send(one[0], other[1], b"first").await;
    send(one[0], other[1], b"").await;
    let first = waited(Operation::Receive, &[other[0]], &[]).await.expect("a datagram");
    assert_eq!((first.numbers.as_slice(), first.texts[0].as_str()), (&[5, one[1], 4][..], LOCAL));
    assert_eq!(data(first), b"first");
    let empty = waited(Operation::Receive, &[other[0]], &[]).await.expect("a datagram");
    assert_eq!(empty.numbers[0], 0);

    waited(Operation::ConnectDatagrams, &[other[0], one[1]], &[LOCAL]).await.expect("connected");
    send(other[0], one[1], b"back").await;
    assert_eq!(data(waited(Operation::Receive, &[one[0]], &[]).await.expect("a datagram")), b"back");

    now(Operation::SetTtl, &[one[0], 3], &[]).expect("changed");
    for hops in [0, 256, NONE] {
        assert_eq!(failure(now(Operation::SetTtl, &[one[0], hops], &[])), error("EINVAL", "setsockopt"));
    }
    now(Operation::SetBroadcast, &[one[0], 1], &[]).expect("changed");
    // The zone is not a part of the name that the DNS knows.
    let nowhere = "fe80::1%no-such-interface";
    let lost = serve(asked(Operation::Send, &[one[0], 9], &[nowhere], b"lost")).await;
    assert_eq!(failure(lost), error("EADDRNOTAVAIL", "send"));
    let connected = waited(Operation::ConnectDatagrams, &[one[0], 9], &[nowhere]).await;
    assert_eq!(failure(connected), error("EADDRNOTAVAIL", "connect"));
    for joins in [1, 0] {
        now(Operation::SetMember, &[one[0], joins], &["224.0.0.251", LOCAL]).expect("changed");
    }
    let alone = now(Operation::SetMember, &[one[0], 1], &["10.0.0.1", ""]);
    assert_eq!(failure(alone), error("EINVAL", "setsockopt"));
    for socket in [one[0], other[0]] {
        now(Operation::CloseDatagrams, &[socket], &[]).expect("closed");
        assert_eq!(failure(waited(Operation::Receive, &[socket], &[]).await), error("EBADF", "recv"));
    }
}

/// The names that need no server.
pub async fn check_names() {
    let lookup = async |host: &str, family: i64| waited(Operation::Lookup, &[family], &[host]).await;
    assert_eq!(lookup("localhost", 4).await.expect("addresses").texts, [LOCAL]);
    assert_eq!(lookup("::1", 0).await.expect("addresses").texts, ["::1"]);
    assert_eq!(lookup("fe80::1%eth0", 6).await.expect("addresses").texts, ["fe80::1%eth0"]);
    assert_eq!(failure(lookup("fe80::1%eth0", 4).await), error("ERR_DNS_NOTFOUND", "getaddrinfo"));
    assert_eq!(failure(lookup("a name", 0).await), error("ERR_DNS_NOTFOUND", "getaddrinfo"));
    let reversed = waited(Operation::Reverse, &[], &["not an address"]).await;
    assert_eq!(failure(reversed), error("ERR_DNS_NOTFOUND", "getaddrinfo"));
}
