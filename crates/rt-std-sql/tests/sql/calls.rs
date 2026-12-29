//! The operations of `std/sql/` that never wait: who gets a connection and who waits. The others run in the programs of
//! `crates/rtc-tests/std/sql/`.

use rt_abi::calls::{Answer, Asked};
use rt_std_sql::calls::MODULE;

const OPEN_FILE: i64 = 0;
const ACQUIRE: i64 = 1;
const RELEASE: i64 = 2;
const DISCARD: i64 = 3;
const CANCEL: i64 = 4;
const CLOSE: i64 = 5;
const STATS: i64 = 6;
const OPEN_SERVER: i64 = 7;

fn ask(operation: i64, numbers: &[i64], texts: &[&str]) -> Result<Answer, Answer> {
    let texts = texts.iter().map(|text| (*text).to_owned()).collect();
    (MODULE.now)(Asked { operation, numbers: numbers.to_vec(), texts, ..Asked::default() })
}

fn numbers(operation: i64, given: &[i64]) -> Vec<i64> {
    ask(operation, given, &[]).expect("an operation that works").numbers
}

fn code(operation: i64, given: &[i64]) -> String {
    ask(operation, given, &[]).expect_err("an operation that fails").texts[0].clone()
}

fn open() -> i64 {
    ask(OPEN_FILE, &[0, 1, 5000], &[":memory:"]).expect("a database").numbers[0]
}

#[test]
fn one_place_goes_from_one_to_the_next() {
    let database = open();
    assert_eq!(numbers(ACQUIRE, &[database]), [1], "the first one opens it");
    let first = numbers(ACQUIRE, &[database]);
    let second = numbers(ACQUIRE, &[database]);
    assert_eq!((first[0], second[0]), (2, 2), "the others wait");
    assert_eq!(numbers(STATS, &[database]), [1, 0, 2, 1]);
    assert_eq!(numbers(CANCEL, &[database, first[1]]), [1]);
    assert_eq!(numbers(CANCEL, &[database, first[1]]), [0], "it does not wait any more");
    assert_eq!(numbers(DISCARD, &[database]), [2, second[1]], "it did not open, and the next one tries");
    assert_eq!(numbers(DISCARD, &[database]), [0]);
    assert_eq!(numbers(STATS, &[database]), [0, 0, 0, 2]);
}

#[test]
fn a_connection_that_is_not_there_gives_its_place() {
    let database = open();
    assert_eq!(numbers(ACQUIRE, &[database]), [1]);
    let waiting = numbers(ACQUIRE, &[database]);
    assert_eq!(numbers(RELEASE, &[database, 12_345]), [2, waiting[1]]);
}

#[test]
fn a_closed_database_names_those_who_wait() {
    let database = open();
    assert_eq!(numbers(ACQUIRE, &[database]), [1]);
    let waiting = numbers(ACQUIRE, &[database]);
    assert_eq!(numbers(CLOSE, &[database]), [waiting[1]]);
    assert_eq!(code(ACQUIRE, &[database]), "ERR_SQL_CLOSED");
    assert_eq!(numbers(CLOSE, &[database]), [], "it is closed already");
}

#[test]
fn what_nobody_opened_is_closed() {
    for operation in [ACQUIRE, RELEASE, DISCARD, CANCEL, CLOSE, STATS, 99] {
        assert_eq!(code(operation, &[-1]), "ERR_SQL_CLOSED", "{operation}");
    }
}

/// The options of a server that nobody gives: the pool, the two times and TLS.
const NO_OPTIONS: [i64; 6] = [-1, -1, -1, -1, -1, 0];

fn open_server(kind: i64, address: &str, options: [i64; 6]) -> Result<Answer, Answer> {
    ask(OPEN_SERVER, &[&[kind][..], &options].concat(), &[address, "shop"])
}

#[test]
fn a_server_opens_with_its_first_query() {
    for (kind, address) in [(0, "postgres://ana@db.example.com/shop"), (1, "mysql://ana@db.example.com/shop")] {
        let database = open_server(kind, address, NO_OPTIONS).expect("a database").numbers[0];
        assert_eq!(numbers(STATS, &[database]), [0, 0, 0, 0]);
        assert_eq!(numbers(ACQUIRE, &[database]), [1], "there is no connection yet");
    }
}

#[test]
fn the_pool_of_a_server_has_the_places_of_its_options() {
    let options = [0, 2, 1000, 1000, 1000, 2];
    let database = open_server(0, "postgres://ana@db.example.com", options).expect("a database").numbers[0];
    let kinds: Vec<i64> = (0..3).map(|_| numbers(ACQUIRE, &[database])[0]).collect();
    assert_eq!(kinds, [1, 1, 2], "two places, and the third one waits");
}

#[test]
fn an_address_of_another_server_is_refused_without_its_password() {
    for (kind, address, text) in [
        (0, "mysql://ana:secret@db", "the address is not one of PostgreSQL"),
        (1, "postgres://ana:secret@db", "the address is not one of MySQL"),
        (1, "mysql://ana:secret@db?charset=x", "the address of a MySQL database has no parameter \"charset\""),
    ] {
        let failure = open_server(kind, address, NO_OPTIONS).expect_err("an error").texts;
        assert_eq!(failure[..2], ["ERR_SQL_DATABASE", text]);
    }
}
