//! The messages, byte by byte.

use rt_std_net::dns::message::{Data, Status, Type, query, response};
use rt_std_net::dns::name::Name;

fn name(text: &str) -> Name {
    Name::parse(text).expect(text)
}

/// The header and the question of a response to `query(7, "a.example", kind)`.
fn start(flags: u16, answers: u16, authorities: u16, kind: Type) -> Vec<u8> {
    let mut message = query(7, &name("a.example"), kind);
    message[2..4].copy_from_slice(&flags.to_be_bytes());
    message[6..8].copy_from_slice(&answers.to_be_bytes());
    message[8..10].copy_from_slice(&authorities.to_be_bytes());
    message
}

/// A record of the name in the question.
fn record(kind: u16, class: u16, ttl: u32, data: &[u8]) -> Vec<u8> {
    let length = u16::try_from(data.len()).expect("short data");
    [&[0xc0, 12], &kind.to_be_bytes()[..], &class.to_be_bytes(), &ttl.to_be_bytes(), &length.to_be_bytes(), data]
        .concat()
}

fn one(kind: Type, data: &[u8]) -> Option<Data> {
    let message = [start(0x8180, 1, 0, kind), record(kind as u16, 1, 60, data)].concat();
    let mut found = response(&message, &query(7, &name("a.example"), kind))?.answers;
    assert_eq!((found.len(), &found[0].name, found[0].ttl), (1, &name("a.example"), 60));
    found.pop().map(|record| record.data)
}

#[test]
fn a_query_has_the_bytes_of_the_standard() {
    let expected = b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x01a\x07example\x00\x00\x1c\x00\x01";
    assert_eq!(query(0x1234, &name("a.example"), Type::Aaaa), expected);
}

#[test]
fn each_type_has_its_data() {
    assert_eq!(one(Type::A, &[192, 0, 2, 1]), Some(Data::Address("192.0.2.1".parse().expect("an address"))));
    let v6 = [0x20, 1, 0xd, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    assert_eq!(one(Type::Aaaa, &v6), Some(Data::Address("2001:db8::1".parse().expect("an address"))));
    assert_eq!(one(Type::Cname, b"\x01b\xc0\x0e"), Some(Data::Name(name("b.example"))));
    assert_eq!(one(Type::Ptr, b"\x01b\x00"), Some(Data::Name(name("b"))));
    let mail = Data::Mail { priority: 10, exchange: name("mx.example") };
    assert_eq!(one(Type::Mx, b"\x00\x0a\x02mx\xc0\x0e"), Some(mail));
    assert_eq!(one(Type::Txt, b"\x02ab\x00\x01\xff"), Some(Data::Text(vec![b"ab".into(), vec![], vec![0xff]])));
    let service = Data::Service { priority: 1, weight: 2, port: 443, target: name("a.example") };
    assert_eq!(one(Type::Srv, b"\x00\x01\x00\x02\x01\xbb\xc0\x0c"), Some(service));
}

#[test]
fn data_of_another_length_is_damaged() {
    for (kind, data) in [
        (Type::A, &b"\x01\x02\x03"[..]),
        (Type::A, b"\x01\x02\x03\x04\x05"),
        (Type::Aaaa, b"\x01\x02\x03\x04"),
        (Type::Cname, b""),
        (Type::Cname, b"\x01b\x00\x00"),
        (Type::Mx, b"\x00"),
        (Type::Txt, b"\x05ab"),
        (Type::Srv, b"\x00\x01\x00\x02\x01\xbb"),
    ] {
        assert_eq!(one(kind, data), None, "{kind:?} {data:?}");
    }
}

#[test]
fn pointers_only_go_backwards() {
    // To itself, to the end, and to a place that points to it.
    for data in [b"\xc0\x27", b"\xc0\xff", b"\xff\xff", b"\x40a"] {
        assert_eq!(one(Type::Cname, data), None, "{data:?}");
    }
}

#[test]
fn a_name_in_a_message_has_the_limit_of_the_dns() {
    // Three labels of 63 and one of 61 or 62, with their lengths and the root: 255 bytes or 256.
    let name = |last: u8| {
        let label = |length: u8| [&[length][..], &vec![b'a'; length.into()]].concat();
        [label(63), label(63), label(63), label(last), vec![0]].concat()
    };
    assert!(one(Type::Cname, &name(61)).is_some());
    assert!(one(Type::Cname, &name(62)).is_none());
}

#[test]
fn a_name_from_a_message_shows_its_strange_bytes() {
    let Some(Data::Name(found)) = one(Type::Cname, b"\x06a.b\\ \xff\x01c\x00") else { panic!("a name") };
    assert_eq!(found.to_string(), "a\\.b\\\\\\032\\255.c");
}

#[test]
fn only_a_response_to_the_query_counts() {
    let asked = query(7, &name("a.example"), Type::A);
    let good = start(0x8180, 0, 0, Type::A);
    assert_eq!(response(&good, &asked).map(|found| found.status), Some(Status::Good));
    let other = |at: usize, byte: u8| {
        let mut message = good.clone();
        message[at] = byte;
        response(&message, &asked)
    };
    assert!(other(1, 8).is_none(), "another number");
    assert!(other(2, 0x01).is_none(), "a query");
    assert!(other(2, 0x89).is_none(), "another operation");
    assert!(other(5, 0).is_none(), "no question");
    assert!(other(5, 2).is_none(), "two questions");
    assert!(other(13, b'b').is_none(), "another name");
    assert!(other(24, 2).is_none(), "another type");
    assert!(other(13, b'A').is_some(), "the case of a letter does not count");
    for cut in 0..good.len() {
        assert!(response(&good[..cut], &asked).is_none(), "{cut} bytes");
    }
}

#[test]
fn a_response_has_its_status() {
    let asked = query(7, &name("a.example"), Type::A);
    let status = |flags| response(&start(flags, 0, 0, Type::A), &asked).map(|found| (found.status, found.truncated));
    assert_eq!(status(0x8183), Some((Status::NoName, false)));
    assert_eq!(status(0x8182), Some((Status::Failed(2), false)));
    assert_eq!(status(0x8380), Some((Status::Good, true)));
    let refused = b"\x00\x07\x80\x05\x00\x00\x00\x00\x00\x00\x00\x00";
    assert_eq!(response(refused, &asked).map(|found| found.status), Some(Status::Failed(5)), "without the question");
    let cut = [start(0x8380, 2, 0, Type::A), record(1, 1, 5, &[1, 2, 3, 4]), vec![0xc0]].concat();
    assert_eq!(response(&cut, &asked).map(|found| found.answers), Some(vec![]), "a truncated answer is not used");
}

#[test]
fn other_records_are_skipped() {
    let asked = query(7, &name("a.example"), Type::A);
    let records =
        [record(46, 1, 5, b"a signature"), record(1, 3, 5, b"another class"), record(1, 1, 0x8000_0001, &[1, 2, 3, 4])];
    let found = response(&[start(0x8180, 3, 0, Type::A), records.concat()].concat(), &asked).expect("a response");
    assert_eq!(found.answers.iter().map(|record| record.ttl).collect::<Vec<_>>(), [0], "a negative time is zero");
}

#[test]
fn an_absence_lasts_the_least_of_the_two_times() {
    let asked = query(7, &name("a.example"), Type::A);
    for (ttl, minimum, expected) in [(300, 60, 60), (30, 60, 30)] {
        let data = [&b"\x00\x00"[..], &[0; 16], &u32::to_be_bytes(minimum)].concat();
        let message = [start(0x8183, 0, 1, Type::A), record(6, 1, ttl, &data)].concat();
        assert_eq!(response(&message, &asked).expect("a response").absent_ttl, Some(expected));
    }
}
