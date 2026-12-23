//! The packets of a server, written from the documentation of the source of MySQL 8.4.

use rt_std_sql::mysql::session::{Config, Event, Session, Tls};
use rt_std_sql::mysql::types::kind;

pub const NONCE: [u8; 20] = [10, 47, 74, 111, 75, 73, 34, 48, 88, 76, 114, 74, 37, 13, 3, 80, 82, 2, 23, 21];
/// What MySQL 8.4 says that it can do.
pub const ALL: u32 = 0xDFFF_FFFF;

/// The packets with their numbers, from this one.
pub fn packets(first: u8, bodies: &[Vec<u8>]) -> Vec<u8> {
    let mut number = first;
    let mut out = Vec::new();
    for body in bodies {
        out.extend_from_slice(&u32::try_from(body.len()).expect("a length").to_le_bytes()[..3]);
        out.push(number);
        out.extend_from_slice(body);
        number = number.wrapping_add(1);
    }
    out
}

pub fn greeting(can: u32, plugin: &str) -> Vec<u8> {
    let [a, b, c, d] = can.to_le_bytes();
    let mut out = b"\x0a8.4.3\0\x07\0\0\0".to_vec();
    out.extend_from_slice(&NONCE[..8]);
    out.extend_from_slice(&[0, a, b, 255, 2, 0, c, d, 21]);
    out.extend_from_slice(&[0; 10]);
    out.extend_from_slice(&NONCE[8..]);
    out.push(0);
    out.extend_from_slice(plugin.as_bytes());
    out.push(0);
    out
}

pub fn finish(tag: u8, rows: u8, last_id: u8, status: u16) -> Vec<u8> {
    let [low, high] = status.to_le_bytes();
    vec![tag, rows, last_id, low, high, 0, 0]
}

pub fn ok(rows: u8, last_id: u8) -> Vec<u8> {
    finish(0, rows, last_id, 2)
}

pub fn end() -> Vec<u8> {
    finish(0xFE, 0, 0, 2)
}

pub fn error(number: u16) -> Vec<u8> {
    [&[0xFF], number.to_le_bytes().as_slice(), b"#42000it failed"].concat()
}

/// A column of a kind, with its character set and its flags.
pub fn column(name: &str, kind: u8, charset: u8, flags: u8) -> Vec<u8> {
    let length = u8::try_from(name.len()).expect("a length");
    let mut out = b"\x03def\x02db\x01t\x05table".to_vec();
    out.push(length);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(b"\0\x0c");
    out.extend_from_slice(&[charset, 0, 0, 1, 0, 0, kind, flags, 0, 0, 0, 0]);
    out
}

pub fn id() -> Vec<u8> {
    column("id", kind::LONG, 63, 0)
}

/// The answer to `COM_STMT_PREPARE`.
pub fn prepared(number: u8, parameters: u8, columns: u8) -> Vec<Vec<u8>> {
    let mut out = vec![vec![0, number, 0, 0, 0, columns, 0, parameters, 0, 0, 0, 0]];
    out.extend((0..parameters).map(|_| column("?", kind::VAR_STRING, 63, 0)));
    out.extend((0..columns).map(|_| id()));
    out
}

pub fn row(id: u8) -> Vec<u8> {
    vec![0, 0, id, 0, 0, 0]
}

/// The answer to a query of a column.
pub fn found(ids: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![vec![1], id()];
    out.extend(ids.iter().map(|id| row(*id)));
    out.push(end());
    out
}

pub fn config(tls: Tls) -> Config {
    Config { user: "ana".into(), password: "secret".into(), database: None, tls }
}

pub fn events(session: &mut Session, bytes: &[u8]) -> Vec<Event> {
    session.feed(bytes);
    std::iter::from_fn(|| session.next_event().expect("an event")).collect()
}

/// What the client wrote: the number of each packet and its bytes.
pub fn sent(session: &mut Session) -> Vec<(u8, Vec<u8>)> {
    let output = session.take_output();
    let mut rest = output.as_slice();
    let mut out = Vec::new();
    while let Some(([a, b, c, number], after)) = rest.split_first_chunk() {
        let length = u32::from_le_bytes([*a, *b, *c, 0]) as usize;
        out.push((*number, after[..length].to_vec()));
        rest = &after[length..];
    }
    out
}

/// The commands that the client wrote.
pub fn commands(session: &mut Session) -> Vec<u8> {
    sent(session).iter().map(|(_, body)| body[0]).collect()
}

/// A connection that takes queries.
pub fn open() -> Session {
    let mut session = Session::new(config(Tls::Off));
    events(&mut session, &packets(0, &[greeting(ALL, "caching_sha2_password")]));
    events(&mut session, &packets(2, &[vec![1, 3], ok(0, 0)]));
    session.take_output();
    assert_eq!(events(&mut session, &packets(1, &[ok(0, 0)])), [Event::Ready]);
    session
}
