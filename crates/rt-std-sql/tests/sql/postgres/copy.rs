//! The binary format of `COPY`, with the bytes of its documentation.

use rt_std_sql::postgres::copy::{Rows, header, trailer, write_row};
use rt_std_sql::postgres::types::kind;
use rt_std_sql::value::{Mismatch, Value};

const KINDS: [u32; 3] = [kind::INT4, kind::TEXT, 1007];

fn rows() -> Vec<Vec<Value>> {
    let list = Value::Array(vec![Value::Int(1)]);
    vec![vec![Value::Int(7), Value::Text("ñ".into()), list], vec![Value::Null, Value::Text(String::new()), Value::Null]]
}

fn data() -> Vec<u8> {
    let mut out = header();
    for row in rows() {
        write_row(&row, &KINDS, &mut out).expect("a row");
    }
    out.extend(trailer());
    out
}

#[test]
fn the_rows_go_and_come_back() {
    let data = data();
    assert!(
        data.starts_with(b"PGCOPY\n\xff\r\n\0\0\0\0\0\0\0\0\0\0\x03\0\0\0\x04\0\0\0\x07\0\0\0\x02\xc3\xb1")
            && data.ends_with(&[0xFF; 2])
    );
    for piece in [1, 5, data.len()] {
        let mut reader = Rows::default();
        let mut found = Vec::new();
        for bytes in data.chunks(piece) {
            assert!(!reader.has_ended());
            reader.feed(bytes);
            while let Some(row) = reader.next_row(&KINDS).expect("a row") {
                found.push(row);
            }
        }
        assert_eq!((found, reader.has_ended()), (rows(), true));
    }
}

#[test]
fn a_row_of_other_types_does_not_go() {
    let mut out = vec![1];
    for row in [
        vec![Value::Int(1)],
        vec![Value::Int(1), Value::Int(2), Value::Null],
        vec![Value::Text("1".into()), Value::Null, Value::Null],
        vec![Value::Null, Value::Null, Value::Array(vec![Value::Bool(true)])],
    ] {
        assert_eq!(write_row(&row, &KINDS, &mut out), Err(Mismatch));
        assert_eq!(out, [1]);
    }
}

#[test]
fn damaged_data_is_an_error() {
    let read = |bytes: &[u8]| {
        let mut reader = Rows::default();
        reader.feed(bytes);
        loop {
            match reader.next_row(&KINDS) {
                Ok(Some(_)) => {}
                Ok(None) => return Ok(reader.has_ended()),
                Err(error) => return Err(error),
            }
        }
    };
    let good = data();
    assert_eq!(read(&good), Ok(true));
    let with = |at: usize, byte: u8| {
        let mut bytes = good.clone();
        bytes[at] = byte;
        bytes
    };
    for (bytes, expected) in [
        (with(0, b'x'), Err(Mismatch)),
        (with(11, 1), Err(Mismatch)),
        (with(14, 1), Ok(true)),
        (with(18, 1), Err(Mismatch)),
        (with(20, 2), Err(Mismatch)),
        (with(24, 3), Err(Mismatch)),
        ([good.clone(), vec![0, 3]].concat(), Err(Mismatch)),
        (good[..good.len() - 1].to_vec(), Ok(false)),
    ] {
        assert_eq!(read(&bytes), expected);
    }
    let mut reader = Rows::default();
    reader.feed(&good);
    while reader.next_row(&KINDS).expect("a row").is_some() {}
    reader.feed(&[0, 3]);
    assert_eq!(reader.next_row(&KINDS), Err(Mismatch), "after the end");
}

/// Each row leaves the rest of its message where it is: with a copy of it for each one, this has no end.
#[test]
fn a_message_of_many_rows_is_read_at_once() {
    const ROWS: usize = 1 << 22;
    let mut reader = Rows::default();
    reader.feed(&header());
    reader.feed(&vec![0; 2 * ROWS]);
    let mut found = 0;
    while reader.next_row(&[]).expect("a row").is_some() {
        found += 1;
    }
    assert_eq!(found, ROWS);
}
