//! crates: rt-std-sql
//! The messages of a server of PostgreSQL: any bytes give events or an error without a panic, a password never
//! goes as it is without TLS, and each query ends once. The first byte says what the client asked for, and the second one is
//! the length of the pieces.

use rt_std_sql::postgres::copy::Rows;
use rt_std_sql::postgres::session::{Config, Event, Session, Tls};
use rt_std_sql::postgres::types::decode;
use rt_std_sql::value::Value;

fn ask(session: &mut Session, kinds: u8) -> u64 {
    if kinds & 1 != 0 {
        session.script("a; b");
    }
    if kinds & 2 != 0 {
        session.start_copy("copy a from stdin");
    }
    if kinds & 4 != 0 {
        session.describe("a");
    }
    session.query("a", vec![Value::Int(1)]);
    session.query("a", vec![Value::Array(vec![Value::Text("b".into())])])
}

/// Reads the input as what a server sends.
pub fn fuzz(data: &[u8]) {
    let [kinds, piece, data @ ..] = data else { return };
    let config =
        Config { user: "a".into(), password: Some("hidden".into()), database: None, parameters: vec![], tls: Tls::Off };
    let mut session = Session::new(config, "n");
    let last = ask(&mut session, *kinds);
    let mut ended = Vec::new();
    let mut kinds = Vec::new();
    let mut copied = Rows::default();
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
                    Event::Started(_, statement) => {
                        kinds = statement.columns.iter().map(|column| column.kind).collect()
                    }
                    Event::Row(_, row) => {
                        assert_eq!(row.len(), kinds.len());
                        for (at, kind) in kinds.iter().enumerate() {
                            let _ = decode(row.get(at), *kind);
                        }
                    }
                    Event::CopyIn(_) => {
                        session.copy(b"x");
                        session.end_copy(None);
                    }
                    Event::CopyData(_, data) => {
                        copied.feed(&data);
                        while let Ok(Some(_)) = copied.next_row(&[23, 25]) {}
                    }
                    Event::Done(id, _) | Event::Failed(id, _) | Event::Described(id, _) => {
                        assert!(id <= last && !ended.contains(&id), "each query ends once");
                        ended.push(id);
                    }
                    Event::Ready | Event::Notification(..) | Event::Notice(_) => {}
                },
            }
        }
        assert!(!session.take_output().windows(6).any(|word| word == b"hidden"));
    }
}
