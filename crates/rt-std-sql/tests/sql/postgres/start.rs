//! From the first byte to the first query.

use rt_std_sql::postgres::scram;
use rt_std_sql::postgres::session::{Config, Error, Event, Session, Tls};

use super::server::{auth, config, error, events, message, ready, sent};

fn fails(session: &mut Session, bytes: &[u8]) -> Error {
    session.feed(bytes);
    session.next_event().unwrap_err()
}

const STARTUP: &[u8] = b"\0\0\0\x27\0\x03\0\0user\0ana\0client_encoding\0UTF8\0\0";

#[test]
fn tls_starts_before_the_name() {
    let mut session = Session::new(config(Tls::Require), "n");
    assert_eq!(session.take_output(), [0, 0, 0, 8, 4, 210, 22, 47]);
    assert_eq!(events(&mut session, b"S"), [Event::StartTls]);
    assert_eq!(session.next_event(), Ok(None));
    assert!(session.take_output().is_empty());
    session.secured(None);
    assert_eq!(session.take_output(), STARTUP);
    let mut session = Session::new(config(Tls::Off), "n");
    assert_eq!(session.take_output(), STARTUP);
    let more = Config {
        database: Some("shop".into()),
        parameters: vec![("application_name".into(), "a\0user\0root".into())],
        ..config(Tls::Off)
    };
    let output = Session::new(more, "n").take_output();
    assert_eq!(&output[8..], b"user\0ana\0database\0shop\0client_encoding\0UTF8\0application_name\0auserroot\0\0");
}

#[test]
fn a_server_without_tls_is_refused_when_it_is_needed() {
    assert_eq!(fails(&mut Session::new(config(Tls::Require), "n"), b"N"), Error::TlsRequired);
    let mut session = Session::new(config(Tls::Prefer), "n");
    session.take_output();
    assert!(events(&mut session, b"N").is_empty());
    assert_eq!(session.take_output(), STARTUP);
    assert_eq!(fails(&mut Session::new(config(Tls::Prefer), "n"), b"E"), Error::Malformed);
    // The bytes after the answer are not of the server but of anyone on the way.
    assert_eq!(fails(&mut Session::new(config(Tls::Require), "n"), b"SR"), Error::Malformed);
    let mut late = Session::new(config(Tls::Require), "n");
    events(&mut late, b"S");
    assert_eq!(fails(&mut late, b"R"), Error::Malformed);
}

/// The exchange of RFC 7677 gives a known proof only for its nonce, so the server of the test answers with the same key.
fn server_final(first: &str, server: &str, last: &str) -> String {
    use rt_crypto::{HashAlgorithm, Sha256, pbkdf2::pbkdf2};
    let mut salted = [0; 32];
    pbkdf2::<Sha256>(b"pencil", &[0], 1, &mut salted);
    let bare = first.splitn(3, ',').nth(2).expect("the first message");
    let without = last.rsplit_once(",p=").expect("a proof").0;
    let key = HashAlgorithm::Sha256.hmac(&salted, b"Server Key");
    let signature = HashAlgorithm::Sha256.hmac(key.as_ref(), format!("{bare},{server},{without}").as_bytes());
    let text = rt_std_encoding::base64::encode(signature.as_ref(), false, true);
    format!("v={}", String::from_utf8(text).expect("text"))
}

/// Enters with a password and gives the mechanism and the session.
fn enter(mut session: Session, offered: &[u8]) -> (String, Session) {
    session.take_output();
    assert!(events(&mut session, &auth(10, offered)).is_empty());
    let (tag, body) = sent(&session.take_output()).remove(0);
    let end = body.iter().position(|byte| *byte == 0).expect("the end of the name");
    let name = String::from_utf8(body[..end].to_vec()).expect("a name");
    let first = String::from_utf8(body[end + 5..].to_vec()).expect("a message");
    assert_eq!(
        (tag, &body[end + 1..end + 5]),
        (b'p', u32::try_from(first.len()).expect("a length").to_be_bytes().as_slice())
    );
    let server = "r=nx,s=AA==,i=1";
    assert!(events(&mut session, &auth(11, server.as_bytes())).is_empty());
    let last = String::from_utf8(sent(&session.take_output()).remove(0).1).expect("a message");
    let end = [auth(12, server_final(&first, server, &last).as_bytes()), auth(0, b"")].concat();
    assert!(events(&mut session, &end).is_empty());
    (name, session)
}

#[test]
fn the_password_goes_with_scram() {
    let secured = |certificate: Option<Vec<u8>>| {
        let mut session = Session::new(config(Tls::Require), "n");
        events(&mut session, b"S");
        session.secured(certificate);
        session
    };
    let both = b"SCRAM-SHA-256-PLUS\0SCRAM-SHA-256\0\0";
    assert_eq!(enter(Session::new(config(Tls::Off), "n"), both).0, "SCRAM-SHA-256");
    assert_eq!(enter(secured(None), both).0, "SCRAM-SHA-256");
    assert_eq!(enter(secured(Some(vec![7; 32])), both).0, "SCRAM-SHA-256-PLUS");
    let (name, mut session) = enter(secured(Some(vec![7; 32])), b"SCRAM-SHA-256\0\0");
    assert_eq!(name, "SCRAM-SHA-256");
    let more = [
        message(b'S', b"server_version\x0017.2\0"),
        message(b'S', b"TimeZone\0GMT\0"),
        message(b'S', b"TimeZone\0UTC\0"),
        message(b'K', &[0, 0, 0, 7, 1, 2, 3, 4]),
    ];
    assert!(events(&mut session, &more.concat()).is_empty());
    assert_eq!(events(&mut session, &ready(b'I')), [Event::Ready]);
    assert_eq!(
        (session.parameter("server_version"), session.parameter("TimeZone"), session.parameter("x")),
        (Some("17.2"), Some("UTC"), None)
    );
    assert_eq!(session.cancel_request(), Some(vec![0, 0, 0, 16, 4, 210, 22, 46, 0, 0, 0, 7, 1, 2, 3, 4]));
    session.close();
    assert_eq!(session.take_output(), b"X\0\0\0\x04");
}

#[test]
fn an_impostor_never_enters() {
    let start = || {
        let mut session = Session::new(config(Tls::Off), "n");
        events(&mut session, &auth(10, b"SCRAM-SHA-256\0\0"));
        session
    };
    assert_eq!(fails(&mut start(), &auth(0, b"")), Error::Scram(scram::Error::Impostor), "without a proof");
    let mut session = start();
    events(&mut session, &auth(11, b"r=nx,s=AA==,i=1"));
    assert_eq!(fails(&mut session, &auth(12, b"v=AAAA")), Error::Scram(scram::Error::Impostor));
    assert_eq!(fails(&mut start(), &auth(11, b"r=other")), Error::Scram(scram::Error::Malformed));
    for wrong in [
        auth(11, b"\xff"),
        auth(12, b"\xff"),
        auth(10, b"SCRAM-SHA-256\0\0"),
        auth(3, b""),
        ready(b'I'),
        message(b'1', b""),
    ] {
        assert_eq!(fails(&mut start(), &wrong), Error::Malformed);
    }
    assert_eq!(start().cancel_request(), None);
}

#[test]
fn a_password_is_never_seen_on_the_way() {
    let clear = || Session::new(config(Tls::Off), "n");
    for ask in [auth(3, b""), auth(5, b"salt"), auth(7, b""), auth(10, b"SCRAM-SHA-512\0\0")] {
        assert_eq!(fails(&mut clear(), &ask), Error::UnknownAuth);
    }
    let mut session = Session::new(config(Tls::Require), "n");
    events(&mut session, b"S");
    session.secured(None);
    session.take_output();
    assert!(events(&mut session, &auth(3, b"")).is_empty());
    assert_eq!(session.take_output(), b"p\0\0\0\x0bpencil\0");
    assert_eq!(events(&mut session, &[auth(0, b""), ready(b'I')].concat()), [Event::Ready]);
    let without = Config { password: None, ..config(Tls::Off) };
    assert_eq!(fails(&mut Session::new(without, "n"), &auth(10, b"SCRAM-SHA-256\0\0")), Error::NoPassword);
}

#[test]
fn a_server_that_refuses_gives_its_reason() {
    let mut session = Session::new(config(Tls::Off), "n");
    let Error::Server(reason) = fails(&mut session, &error("28P01", &[])) else { panic!("another error") };
    assert_eq!((reason.code.as_str(), reason.to_string().as_str()), ("28P01", "it failed (28P01)"));
    let mut session = Session::new(config(Tls::Off), "n");
    let old = [message(b'v', &[0; 8]), auth(0, b""), message(b'v', &[0; 8]), ready(b'I')].concat();
    assert_eq!(events(&mut session, &old), [Event::Ready]);
    let mut session = Session::new(config(Tls::Off), "n");
    assert_eq!(fails(&mut session, &[auth(0, b""), ready(b'T')].concat()), Error::Malformed);
}

#[test]
fn every_error_has_its_text() {
    let mut session = Session::new(config(Tls::Off), "n");
    let server = fails(&mut session, &error("57P01", &[]));
    for (error, text) in [
        (Error::TlsRequired, "the server of PostgreSQL has no TLS, and the options ask for it"),
        (Error::NoPassword, "the server of PostgreSQL asks for a password"),
        (Error::UnknownAuth, "the server of PostgreSQL does not ask for the password with SCRAM-SHA-256"),
        (Error::Scram(scram::Error::Impostor), "the server did not prove that it knows the password"),
        (server, "it failed (57P01)"),
        (Error::Malformed, "the server sent bytes that are not of the protocol of PostgreSQL"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
