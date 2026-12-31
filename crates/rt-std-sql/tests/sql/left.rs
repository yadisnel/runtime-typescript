//! A connection that closes while its query runs, whose server is told to stop it with another connection, and one whose
//! server closes it while nobody uses it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::pin::pin;
use std::sync::mpsc::channel;
use std::task::{Context, Poll, Waker};
use std::thread;

use rt_abi::calls::{Asked, AtEnd};
use rt_std_sql::calls::{MODULE, serve};

use super::mysql::server as mysql;
use super::postgres::server as postgres;

const OPEN_FILE: i64 = 0;
const ACQUIRE: i64 = 1;
const RELEASE: i64 = 2;
const OPEN_SERVER: i64 = 7;
const CONNECT: i64 = 20;
const QUERY: i64 = 21;
const SCRIPT: i64 = 22;
const START: i64 = 23;
const END: i64 = 25;
const LEAVE: i64 = 33;
const WAIT: i64 = 34;

fn asked(operation: i64, numbers: &[i64], texts: &[&str]) -> Asked {
    let texts = texts.iter().map(|text| (*text).to_owned()).collect();
    Asked { operation, numbers: numbers.to_vec(), texts, ..Asked::default() }
}

/// Runs an operation. Without the engine the sockets block, so it ends the first time.
fn run(operation: i64, numbers: &[i64], texts: &[&str]) -> Vec<i64> {
    let served = pin!(serve(asked(operation, numbers, texts)));
    match served.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok(answer)) => answer.numbers,
        other => panic!("{other:?}"),
    }
}

fn open(kind: i64, address: &str) -> i64 {
    let numbers = [kind, -1, -1, -1, -1, -1, 1];
    (MODULE.now)(asked(OPEN_SERVER, &numbers, &[address, ""])).expect("a database").numbers[0]
}

/// What the client says next.
fn heard(stream: &mut TcpStream) -> Vec<u8> {
    let mut room = [0; 4096];
    let count = stream.read(&mut room).expect("a client that speaks");
    room[..count].to_vec()
}

/// Reads what the client says before each answer.
fn talk(stream: &mut TcpStream, answers: &[Vec<u8>]) {
    for answer in answers {
        heard(stream);
        stream.write_all(answer).expect("a client that listens");
    }
}

/// Starts a query whose rows do not end, and leaves its connection.
fn leave_a_query(database: i64) {
    let connection = run(CONNECT, &[database], &[])[0];
    run(START, &[connection], &["select id from t", ""]);
    run(LEAVE, &[connection], &[]);
}

#[test]
fn postgres_gets_a_cancel_request() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("postgres://ana:pencil@{}/shop", listener.local_addr().expect("an address"));
    let server = thread::spawn(move || {
        let (mut first, _) = listener.accept().expect("a client");
        let ready = [postgres::auth(0, b""), postgres::message(b'K', &[0, 0, 0, 7, 1, 2, 3, 4]), postgres::ready(b'I')];
        let described = postgres::described(&[], &[("id", 23)]);
        let begun = [postgres::message(b'2', b""), postgres::row(&[Some(&[0, 0, 0, 7])])];
        talk(&mut first, &[ready.concat(), described, begun.concat()]);
        let (mut second, _) = listener.accept().expect("the client that cancels");
        let request = heard(&mut second);
        drop(second);
        (request, heard(&mut first))
    });
    leave_a_query(open(0, &address));
    let (request, last) = server.join().expect("the server");
    assert_eq!(request, [0, 0, 0, 16, 4, 210, 22, 46, 0, 0, 0, 7, 1, 2, 3, 4]);
    assert_eq!(postgres::tags(&last), "X");
}

#[test]
fn mysql_gets_a_query_that_kills_the_other() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("mysql://ana:secret@{}/shop", listener.local_addr().expect("an address"));
    let server = thread::spawn(move || {
        let enter = |listener: &TcpListener| {
            let (mut stream, _) = listener.accept().expect("a client");
            let hello = mysql::packets(0, &[mysql::greeting(mysql::ALL, "caching_sha2_password")]);
            stream.write_all(&hello).expect("a client that listens");
            let known = mysql::packets(2, &[vec![1, 3], mysql::ok(0, 0)]);
            talk(&mut stream, &[known, mysql::packets(1, &[mysql::ok(0, 0)])]);
            stream
        };
        let mut first = enter(&listener);
        let begun = mysql::packets(1, &[vec![1], mysql::id(), mysql::row(1)]);
        talk(&mut first, &[mysql::packets(1, &mysql::prepared(1, 0, 1)), begun]);
        let mut second = enter(&listener);
        let killed = heard(&mut second);
        second.write_all(&mysql::packets(1, &[mysql::ok(0, 0)])).expect("a client that listens");
        killed
    });
    leave_a_query(open(1, &address));
    let killed = server.join().expect("the server");
    assert_eq!(&killed[5..], b"KILL QUERY 7");
}

#[test]
fn a_file_is_never_left_in_the_middle() {
    let at_end = |operation, subject: i64| (MODULE.at_end)(&asked(operation, &[subject], &[]));
    let file = (MODULE.now)(asked(OPEN_FILE, &[0, 1, 5000], &[":memory:"])).expect("a database").numbers[0];
    let connection = run(CONNECT, &[file], &[])[0];
    assert_eq!([at_end(CONNECT, file), at_end(QUERY, connection)], [AtEnd::Finishes; 2]);
    assert_eq!([at_end(END, connection), at_end(LEAVE, connection)], [AtEnd::Closes; 2]);
    let server = open(0, "postgres://ana@localhost/shop");
    assert_eq!([at_end(CONNECT, server), at_end(QUERY, 0), at_end(WAIT, 0)], [AtEnd::Follows; 3]);
    let waits = pin!(serve(asked(WAIT, &[], &[])));
    assert!(waits.poll(&mut Context::from_waker(Waker::noop())).is_pending());
}

#[test]
fn another_connection_takes_the_place_of_one_that_its_server_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("postgres://ana:pencil@{}/shop", listener.local_addr().expect("an address"));
    let (order, is_to_close) = channel();
    let (notice, is_closed) = channel();
    let server = thread::spawn(move || {
        let done = [postgres::message(b'C', b"SET\0"), postgres::ready(b'I')].concat();
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("a client");
            talk(&mut stream, &[[postgres::auth(0, b""), postgres::ready(b'I')].concat(), done.clone()]);
            is_to_close.recv().expect("the test");
            drop(stream);
            notice.send(()).expect("the test");
        }
    });
    let now = |operation, numbers: &[i64]| (MODULE.now)(asked(operation, numbers, &[])).expect("an answer").numbers;
    let database = open(0, &address);
    assert_eq!(now(ACQUIRE, &[database]), [1], "there is none yet");
    let connection = run(CONNECT, &[database], &[])[0];
    run(SCRIPT, &[connection], &["set a = 1"]);
    assert_eq!(now(RELEASE, &[database, connection]), [0]);
    order.send(()).expect("the server");
    is_closed.recv().expect("the server");
    assert_eq!(now(ACQUIRE, &[database]), [0, connection]);
    run(SCRIPT, &[connection], &["set a = 2"]);
    order.send(()).expect("the server");
    server.join().expect("both connections");
}
