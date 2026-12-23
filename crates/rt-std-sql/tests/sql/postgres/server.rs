//! The messages of a server, written from the tables of the documentation of PostgreSQL 17.

use rt_std_sql::postgres::session::{Config, Event, Session, Tls};

pub fn message(tag: u8, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len() + 4).expect("a length");
    [&[tag], length.to_be_bytes().as_slice(), body].concat()
}

pub fn auth(kind: u32, more: &[u8]) -> Vec<u8> {
    message(b'R', &[kind.to_be_bytes().as_slice(), more].concat())
}

pub fn ready(state: u8) -> Vec<u8> {
    message(b'Z', &[state])
}

pub fn error(code: &str, more: &[(u8, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, text) in [(b'S', "FEHLER"), (b'V', "ERROR"), (b'C', code), (b'M', "it failed")].iter().chain(more) {
        body.push(*name);
        body.extend_from_slice(text.as_bytes());
        body.push(0);
    }
    body.push(0);
    message(b'E', &body)
}

pub fn parameters(kinds: &[u32]) -> Vec<u8> {
    let mut body = u16::try_from(kinds.len()).expect("a count").to_be_bytes().to_vec();
    body.extend(kinds.iter().flat_map(|kind| kind.to_be_bytes()));
    message(b't', &body)
}

pub fn columns(columns: &[(&str, u32)]) -> Vec<u8> {
    if columns.is_empty() {
        return message(b'n', b"");
    }
    let mut body = u16::try_from(columns.len()).expect("a count").to_be_bytes().to_vec();
    for (name, kind) in columns {
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(b"\0\0\0\x40\x01\0\x02");
        body.extend_from_slice(&kind.to_be_bytes());
        body.extend_from_slice(&[0, 4, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0]);
    }
    message(b'T', &body)
}

pub fn row(values: &[Option<&[u8]>]) -> Vec<u8> {
    let mut body = u16::try_from(values.len()).expect("a count").to_be_bytes().to_vec();
    for value in values {
        match value {
            None => body.extend_from_slice(&[0xFF; 4]),
            Some(bytes) => {
                body.extend_from_slice(&u32::try_from(bytes.len()).expect("a length").to_be_bytes());
                body.extend_from_slice(bytes);
            }
        }
    }
    message(b'D', &body)
}

pub fn complete(tag: &str) -> Vec<u8> {
    message(b'C', format!("{tag}\0").as_bytes())
}

/// The answer to `Parse` and `Describe`.
pub fn described(kinds: &[u32], names: &[(&str, u32)]) -> Vec<u8> {
    [message(b'1', b""), parameters(kinds), columns(names), ready(b'I')].concat()
}

/// The answer to a query that ran.
pub fn ran(rows: &[Vec<u8>], tag: &str, state: u8) -> Vec<u8> {
    [message(b'2', b""), rows.concat(), complete(tag), ready(state)].concat()
}

/// The tags of what the client wrote.
pub fn tags(output: &[u8]) -> String {
    sent(output).iter().map(|(tag, _)| char::from(*tag)).collect()
}

/// The messages that the client wrote.
pub fn sent(output: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut rest = output;
    let mut out = Vec::new();
    while let Some((tag, after)) = rest.split_first() {
        let (length, _) = after.split_first_chunk::<4>().expect("a length");
        let length = usize::try_from(u32::from_be_bytes(*length)).expect("a length");
        out.push((*tag, after[4..length].to_vec()));
        rest = &after[length..];
    }
    out
}

pub fn config(tls: Tls) -> Config {
    Config { user: "ana".into(), password: Some("pencil".into()), database: None, parameters: vec![], tls }
}

pub fn events(session: &mut Session, bytes: &[u8]) -> Vec<Event> {
    session.feed(bytes);
    std::iter::from_fn(|| session.next_event().expect("an event")).collect()
}

/// A connection that takes queries.
pub fn open() -> Session {
    let mut session = Session::new(config(Tls::Off), "nonce");
    let start = [auth(0, b""), message(b'K', &[0, 0, 0, 7, 1, 2, 3, 4]), ready(b'I')].concat();
    assert_eq!(events(&mut session, &start), [Event::Ready]);
    session.take_output();
    session
}
