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
