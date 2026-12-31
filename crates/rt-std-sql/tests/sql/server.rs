//! A connection over a transport that has the answers of the server ready.

use std::collections::VecDeque;
use std::future::ready;
use std::io;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use rt_std_sql::dialect::Session;
use rt_std_sql::failure::Failure;
use rt_std_sql::packed::{put, values};
use rt_std_sql::postgres::copy;
use rt_std_sql::postgres::session::Tls;
use rt_std_sql::postgres::types::kind;
use rt_std_sql::question::{Outcome, Question};
use rt_std_sql::server::{Server, Transport};
use rt_std_sql::value::Value;
use rt_std_sql::{mysql as my, postgres as pg};

use crate::mysql::server as mysql;
use crate::postgres::server as postgres;

type Written = Arc<Mutex<Vec<u8>>>;

/// Gives one answer each time that the client reads, and the end of the connection after the last one.
struct Script {
    answers: VecDeque<Vec<u8>>,
    written: Written,
    has_tls: bool,
    /// What the server says while nobody asks it for anything.
    said: VecDeque<Vec<u8>>,
}

impl Transport for Script {
    fn read(&mut self) -> impl Future<Output = io::Result<Vec<u8>>> {
        ready(Ok(self.answers.pop_front().unwrap_or_default()))
    }

    fn glance(&mut self) -> impl Future<Output = Option<io::Result<Vec<u8>>>> {
        ready(self.said.pop_front().map(Ok))
    }

    fn write(&mut self, bytes: Vec<u8>) -> impl Future<Output = io::Result<()>> {
        self.written.lock().expect("the bytes").extend(bytes);
        ready(Ok(()))
    }

    fn secure(&mut self) -> impl Future<Output = io::Result<Option<Vec<u8>>>> {
        ready(if self.has_tls { Ok(None) } else { Err(io::Error::other("no certificate")) })
    }
}

/// What a future gives, when nothing in it waits.
fn now<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("it waits"),
    }
}

fn postgres_with(tls: Tls, answers: Vec<Vec<u8>>) -> (Result<Server<Script>, Failure>, Written) {
    let written = Written::default();
    let session = pg::session::Session::new(postgres::config(tls), "nonce");
    let script = Script {
        answers: answers.into(),
        written: Arc::clone(&written),
        has_tls: tls == Tls::Prefer,
        said: VecDeque::new(),
    };
    (now(Server::open(Session::Postgres(Box::new(session)), script)), written)
}

fn welcome() -> Vec<u8> {
    [postgres::auth(0, b""), postgres::ready(b'I')].concat()
}

fn open(answers: &[Vec<u8>]) -> (Server<Script>, Written) {
    let answers = [&[welcome()], answers].concat();
    let (server, written) = postgres_with(Tls::Off, answers);
    written.lock().expect("the bytes").clear();
    (server.unwrap_or_else(|failure| panic!("{failure:?}")), written)
}

fn question(text: &str, fields: &str) -> Question {
    Question { text: text.into(), values: Vec::new(), fields: fields.into() }
}

fn found(outcome: &Outcome) -> Vec<Value> {
    values(&outcome.rows).expect("the rows")
}

fn number(value: i32) -> Vec<u8> {
    postgres::row(&[Some(&value.to_be_bytes())])
}

const ID: &[(&str, u32)] = &[("id", kind::INT4)];

#[test]
fn a_connection_starts_tls_when_the_server_has_it() {
    let (server, written) = postgres_with(Tls::Prefer, vec![b"S".to_vec(), welcome()]);
    assert!(server.is_ok_and(|server| server.is_idle()));
    assert_eq!(written.lock().expect("the bytes")[..8], [0, 0, 0, 8, 4, 210, 22, 47]);
    let (server, _) = postgres_with(Tls::Require, vec![b"S".to_vec(), welcome()]);
    let failure = server.err().expect("a failure");
    assert_eq!((failure.code, failure.message.as_str()), ("ERR_SQL_CONNECTION", "no certificate"));
}

#[test]
fn a_connection_that_the_server_refuses_says_why() {
    let (server, _) = postgres_with(Tls::Off, vec![postgres::error("28P01", &[])]);
    let failure = server.err().expect("a failure");
    assert_eq!((failure.code, failure.sql_state.as_str()), ("ERR_SQL_CONNECTION", "28P01"));
    let (server, _) = postgres_with(Tls::Off, vec![]);
    assert_eq!(server.err().expect("a failure").message, "the server closed the connection");
}

#[test]
fn a_query_gives_the_rows_of_its_type() {
    let answers = [
        postgres::described(&[], ID),
        postgres::ran(&[number(7), number(8)], "SELECT 2", b'I'),
        postgres::ran(&[number(9)], "SELECT 1", b'T'),
    ];
    let (mut server, _) = open(&answers);
    let outcome = now(server.query(question("select id from t", "i32 id"))).expect("the rows");
    assert_eq!((outcome.count, outcome.affected, outcome.last_id), (2, 2, None));
    assert_eq!(found(&outcome), [Value::Int(7), Value::Int(8)]);
    let failure = now(server.query(question("select id from t", "i32 other"))).expect_err("no column");
    assert_eq!(failure.code, "ERR_SQL_DECODE");
    assert!(!server.is_idle(), "it has a transaction");
}

#[test]
fn a_failure_of_the_server_leaves_the_connection_open() {
    let details = [(b'n', "users_name_key"), (b'D', "it is there"), (b'P', "8")];
    let refused = [postgres::error("23505", &details), postgres::ready(b'I')].concat();
    let ran = [postgres::message(b'2', b""), postgres::complete("BEGIN"), postgres::ready(b'I')].concat();
    let (mut server, _) = open(&[refused, postgres::described(&[], &[]), ran]);
    let failure = now(server.query(question("insert", ""))).expect_err("a failure");
    assert_eq!((failure.code, failure.sql_state.as_str(), failure.position), ("ERR_SQL_QUERY", "23505", 8));
    assert_eq!((failure.constraint.as_str(), failure.detail.as_str()), ("users_name_key", "it is there"));
    assert!(server.is_idle());
    assert_eq!(now(server.query(question("begin", ""))), Ok(Outcome::default()));
    let lost = now(server.query(question("begin", ""))).expect_err("no more answers");
    assert_eq!(lost.code, "ERR_SQL_CONNECTION");
    assert_eq!(now(server.query(question("begin", ""))).expect_err("a lost one").code, "ERR_SQL_CLOSED");
    assert!(!server.is_idle());
}

#[test]
fn a_cursor_gives_its_rows_in_parts() {
    let rows: Vec<Vec<u8>> = (0..300).map(number).collect();
    let (mut server, _) = open(&[
        postgres::described(&[], ID),
        postgres::ran(&rows, "SELECT 300", b'I'),
        postgres::ran(&[], "SELECT 0", b'I'),
    ]);
    let cursor = now(server.start(question("select id from t", ""))).expect("a cursor");
    let counts: Vec<i64> = (0..3).map(|_| now(server.next_rows(cursor, "i32 id")).expect("the rows").count).collect();
    assert_eq!(counts, [256, 44, 0]);
    server.end(cursor);
    assert_eq!(now(server.next_rows(cursor, "i32 id")).expect_err("no cursor").code, "ERR_SQL_CLOSED");
    let left = now(server.start(question("select id from t", ""))).expect("a cursor");
    server.end(left);
    assert_eq!(now(server.next_rows(left, "i32 id")).expect_err("no cursor").code, "ERR_SQL_CLOSED");
}

/// The answers that say the types of the columns, up to the start of the `COPY`, which is a statement like any other.
fn before_copy(tag: u8) -> Vec<Vec<u8>> {
    let start = [postgres::message(b'2', b""), postgres::message(tag, &[1, 0, 1, 0, 1])].concat();
    vec![postgres::described(&[], ID), postgres::ran(&[], "SELECT 0", b'I'), postgres::described(&[], &[]), start]
}

fn copied(tag: &str) -> Vec<u8> {
    [postgres::complete(tag), postgres::ready(b'I')].concat()
}

#[test]
fn rows_are_copied_to_a_table() {
    let (mut server, written) = open(&[before_copy(b'G'), vec![copied("COPY 2")]].concat());
    let to = now(server.copy_in("\"t\"", "\"id\"")).expect("a copy");
    let mut rows = Vec::new();
    for value in [Value::Int(7), Value::Int(8)] {
        put(&value, &mut rows);
    }
    now(server.send_rows(&to, &rows)).expect("the rows go");
    let mut wrong = Vec::new();
    put(&Value::Bool(true), &mut wrong);
    assert_eq!(now(server.send_rows(&to, &wrong)).expect_err("another type").code, "ERR_SQL_PARAMETER");
    assert_eq!(now(server.end_copy(to, None)), Ok(2));
    assert!(server.is_idle());
    let sent = postgres::sent(&written.lock().expect("the bytes"));
    let data: Vec<u8> = sent.iter().filter(|(tag, _)| *tag == b'd').flat_map(|(_, body)| body.clone()).collect();
    let mut expected = copy::header();
    for value in [7, 8] {
        copy::write_row(&[Value::Int(value)], &[kind::INT4], &mut expected).expect("a row");
    }
    expected.extend(copy::trailer());
    assert_eq!(data, expected);
}

#[test]
fn a_copy_with_a_reason_takes_its_rows_back() {
    let refused = [postgres::error("57014", &[]), postgres::ready(b'I')].concat();
    let (mut server, _) = open(&[before_copy(b'G'), vec![refused]].concat());
    let to = now(server.copy_in("\"t\"", "\"id\"")).expect("a copy");
    assert_eq!(now(server.end_copy(to, Some("the program stopped"))), Ok(0));
    assert!(server.is_idle());
}

#[test]
fn rows_are_copied_from_a_query() {
    let mut data = copy::header();
    for value in [7, 8] {
        copy::write_row(&[Value::Int(value)], &[kind::INT4], &mut data).expect("a row");
    }
    data.extend(copy::trailer());
    let (first, second) = data.split_at(25);
    let parts = [first, second].map(|part| postgres::message(b'd', part)).to_vec();
    let end = [postgres::message(b'c', b""), copied("COPY 2")].concat();
    let (mut server, _) = open(&[before_copy(b'H'), parts, vec![end]].concat());
    let mut from = now(server.copy_out(&question("select id from t", ""))).expect("a copy");
    let mut all = Vec::new();
    loop {
        let outcome = now(server.copied_rows(&mut from, "i32 id")).expect("the rows");
        if outcome.count == 0 {
            break;
        }
        all.extend(found(&outcome));
    }
    assert_eq!(all, [Value::Int(7), Value::Int(8)]);
    assert!(server.is_idle());
}

#[test]
fn a_notification_comes_with_its_channel() {
    let notification = postgres::message(b'A', b"\0\0\0\x07orders\x0042\0");
    let (mut server, _) = open(&[notification]);
    assert_eq!(now(server.notified()), Ok(("orders".into(), "42".into())));
    assert_eq!(now(server.notified()).expect_err("no more").code, "ERR_SQL_CONNECTION");
}

#[test]
fn mysql_goes_the_same_way() {
    let session = Session::MySql(Box::new(my::session::Session::new(mysql::config(Tls::Off))));
    let answers = vec![
        mysql::packets(0, &[mysql::greeting(mysql::ALL, "caching_sha2_password")]),
        mysql::packets(2, &[vec![1, 3], mysql::ok(0, 0)]),
        mysql::packets(1, &[mysql::ok(0, 0)]),
        mysql::packets(1, &mysql::prepared(1, 0, 1)),
        mysql::packets(1, &mysql::found(&[7, 8])),
        mysql::packets(1, &[mysql::error(1064)]),
        mysql::packets(1, &mysql::prepared(2, 0, 0)),
        mysql::packets(1, &[mysql::ok(3, 9)]),
    ];
    let script = Script { answers: answers.into(), written: Written::default(), has_tls: false, said: VecDeque::new() };
    let mut server = now(Server::open(session, script)).unwrap_or_else(|failure| panic!("{failure:?}"));
    let outcome = now(server.query(question("select id from t", "i32 id"))).expect("the rows");
    assert_eq!(found(&outcome), [Value::Int(7), Value::Int(8)]);
    let failure = now(server.query(question("selec", ""))).expect_err("a failure");
    assert_eq!((failure.code, failure.sql_state.as_str()), ("ERR_SQL_QUERY", "42000"));
    let outcome = now(server.query(question("insert", ""))).expect("an insert");
    assert_eq!((outcome.affected, outcome.last_id), (3, Some(9)));
    assert_eq!(now(server.copy_in("t", "id")).expect_err("no COPY").code, "ERR_SQL_QUERY");
}

/// A connection to a server that says `said` while it rests, and whether it is still of use.
fn rested(said: &[Vec<u8>]) -> (Server<Script>, bool) {
    let session = pg::session::Session::new(postgres::config(Tls::Off), "nonce");
    let answers = VecDeque::from([welcome()]);
    let script = Script { answers, written: Written::default(), has_tls: false, said: said.to_vec().into() };
    let mut server = now(Server::open(Session::Postgres(Box::new(session)), script)).unwrap_or_else(|_| panic!("open"));
    let is_awake = now(server.is_awake());
    (server, is_awake)
}

#[test]
fn a_connection_that_rests_sees_its_server_leave() {
    assert!(rested(&[]).1, "nothing came");
    let notified = postgres::message(b'A', b"\0\0\0\x07orders\0one\0");
    let (mut server, is_awake) = rested(&[postgres::message(b'S', b"TimeZone\0UTC\0"), notified]);
    assert!(is_awake, "a server may speak first");
    assert_eq!(now(server.notified()).expect("what came"), ("orders".to_owned(), "one".to_owned()));
    for said in [Vec::new(), postgres::error("57P01", &[]), b"no protocol at all".to_vec()] {
        let (server, is_awake) = rested(&[said]);
        assert!(!is_awake && !server.is_idle(), "nobody else gets it");
    }
}
