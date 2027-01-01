//! crates: rt-std-sql
//! The packets of a server of MySQL: any bytes give events or an error without a panic, a password never goes as
//! it is without TLS, and each query ends once and in order. The first byte says what the client asked for, and the second one
//! is the length of the pieces.

use rt_std_sql::mysql::session::{Config, Event, Session, Tls};
use rt_std_sql::mysql::types::decode;
use rt_std_sql::value::Value;

/// Reads the input as what a server sends.
pub fn fuzz(data: &[u8]) {
    let [kinds, piece, data @ ..] = data else { return };
    let config = Config { user: "a".into(), password: "hidden".into(), database: Some("b".into()), tls: Tls::Off };
    let mut session = Session::new(config);
    if kinds & 1 != 0 {
        session.script("a; b");
    }
    if kinds & 2 != 0 {
        session.describe("a");
    }
    session.query("a", vec![]);
    session.query("a", vec![Value::Int(1)]);
    let last = session.query("b", vec![Value::Text("c".into()), Value::Null]);
    let mut ended = 0;
    let mut columns = None;
    for bytes in data.chunks(usize::from(*piece).max(1)) {
        session.feed(bytes);
        loop {
            match session.next_event() {
                Err(error) => {
                    assert!(!error.to_string().is_empty());
                    return;
                }
                Ok(None) => break,
                Ok(Some(event)) => match event {
                    Event::StartTls => panic!("nobody asked for it"),
                    Event::Ready => {}
                    Event::Started(_, started) => columns = Some(started),
                    Event::Row(_, row) => {
                        let columns = columns.as_deref().expect("the columns come first");
                        assert_eq!(row.len(), columns.len());
                        for (at, column) in columns.iter().enumerate() {
                            let _ = decode(row.get(at), column);
                        }
                    }
                    Event::Done { id, .. } | Event::Failed(id, _) | Event::Described(id, ..) => {
                        assert!(id > ended && id <= last, "each query ends once and in order");
                        ended = id;
                    }
                },
            }
        }
        assert!(!session.take_output().windows(6).any(|word| word == b"hidden"));
    }
}
