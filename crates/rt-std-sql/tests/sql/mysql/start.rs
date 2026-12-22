//! From the first packet of the server to the first query.

use rt_std_sql::mysql::password::{CACHING_SHA2, NATIVE, proof};
use rt_std_sql::mysql::session::{Config, Error, Event, Session, Tls};

use super::server::{ALL, NONCE, config, error, events, greeting, ok, packets, sent};

const SSL: u32 = 1 << 11;
/// The proof of the password `secret`, from the tests of `go-sql-driver/mysql`.
const PROOF: &str = "f490e76f66d9d86665ce54d98c78d0acfe2fb0b08b423da807144873d30b312c";

fn hex(bytes: &[u8]) -> String {
    let digit = |value: u8| char::from_digit(value.into(), 16).expect("a digit");
    bytes.iter().flat_map(|byte| [digit(byte >> 4), digit(byte & 15)]).collect()
}

fn fails(session: &mut Session, bytes: &[u8]) -> Error {
    session.feed(bytes);
    session.next_event().unwrap_err()
}

/// A connection that got the first packet.
fn greeted(tls: Tls, can: u32, plugin: &str) -> Session {
    let mut session = Session::new(config(tls));
    events(&mut session, &packets(0, &[greeting(can, plugin)]));
    session
}

#[test]
fn the_proofs_are_those_of_another_client() {
    let sha2 = |password: &str| proof(CACHING_SHA2, password, &NONCE).map(|proof| hex(&proof));
    assert_eq!(sha2("secret").as_deref(), Some(PROOF));
    assert_eq!(sha2("secret2").as_deref(), Some("abc3934a012cf342e876071c8ee202de51785b430258a7a0138bc79c4d800bc6"));
    let nonce = [70, 114, 92, 94, 1, 38, 11, 116, 63, 114, 23, 101, 126, 103, 26, 95, 81, 17, 24, 21];
    let expected = [53, 177, 140, 159, 251, 189, 127, 53, 109, 252, 172, 50, 211, 192, 240, 164, 26, 48, 207, 45];
    assert_eq!(proof(NATIVE, "secret", &nonce), Some(expected.to_vec()));
    assert_eq!((proof(NATIVE, "", &NONCE), proof(CACHING_SHA2, "", &NONCE)), (Some(vec![]), Some(vec![])));
    assert_eq!(proof("mysql_clear_password", "secret", &NONCE), None);
}

#[test]
fn the_client_says_who_it_is() {
    let mut session = greeted(Tls::Off, ALL, CACHING_SHA2);
    let output = sent(&mut session);
    let (number, body) = &output[0];
    assert_eq!((output.len(), *number, session.version()), (1, 1, "8.4.3"));
    let can = u32::from_le_bytes(body[..4].try_into().expect("four bytes"));
    // `LOCAL INFILE` (bit 7) would let the server read files of the client.
    assert_eq!(can, 0x010F_A206);
    assert_eq!(body[4..32], [&[0, 0, 0, 64, 45][..], &[0; 23]].concat());
    assert_eq!(
        (&body[32..37], hex(&body[37..69]).as_str(), &body[69..]),
        (&b"ana\0\x20"[..], PROOF, &b"caching_sha2_password\0"[..])
    );
    let more =
        Config { user: "a\0b".into(), password: String::new(), database: Some("sh\0op".into()), tls: Tls::Prefer };
    let mut session = Session::new(more);
    events(&mut session, &packets(0, &[greeting(ALL & !SSL, NATIVE)]));
    let body = sent(&mut session).remove(0).1;
    assert_eq!((body[0] & 8, &body[32..]), (8, &b"ab\0\0shop\0mysql_native_password\0"[..]));
}

#[test]
fn tls_starts_before_the_name() {
    for tls in [Tls::Prefer, Tls::Require] {
        let mut session = Session::new(config(tls));
        assert_eq!(events(&mut session, &packets(0, &[greeting(ALL, CACHING_SHA2)])), [Event::StartTls]);
        assert_eq!(session.next_event(), Ok(None));
        let request = sent(&mut session).remove(0);
        assert_eq!((request.0, request.1.len(), request.1[1] & 8), (1, 32, 8));
        session.secured();
        let answer = sent(&mut session).remove(0);
        assert_eq!((answer.0, &answer.1[..32]), (2, request.1.as_slice()));
        // The server does not know the password yet, so it asks for it as it is.
        assert!(events(&mut session, &packets(3, &[vec![1, 4]])).is_empty());
        assert_eq!(sent(&mut session), [(4, b"secret\0".to_vec())]);
    }
    assert_eq!(
        fails(&mut Session::new(config(Tls::Require)), &packets(0, &[greeting(ALL & !SSL, NATIVE)])),
        Error::TlsRequired
    );
    let mut session = greeted(Tls::Require, ALL, NATIVE);
    session.secured();
    session.take_output();
    let asked = fails(&mut session, &packets(3, &[vec![1, 4]]));
    assert_eq!(asked, Error::Malformed, "the old plugin never asks for it");
    assert!(session.take_output().is_empty());
    let mut session = greeted(Tls::Require, ALL, NATIVE);
    assert_eq!(fails(&mut session, &packets(2, &[ok(0, 0)])), Error::Malformed, "of anyone on the way");
}

#[test]
fn the_connection_has_its_clock_in_utc() {
    let mut session = greeted(Tls::Off, ALL, CACHING_SHA2);
    let id = session.query("select 1", vec![]);
    session.take_output();
    assert!(events(&mut session, &packets(2, &[vec![1, 3], ok(0, 0)])).is_empty());
    assert_eq!(sent(&mut session), [(0, b"\x03SET time_zone = '+00:00'".to_vec())]);
    assert_eq!((events(&mut session, &packets(1, &[ok(0, 0)])), id), (vec![Event::Ready], 1));
    assert_eq!(sent(&mut session), [(0, b"\x16select 1".to_vec())]);
    session.close();
    assert_eq!(sent(&mut session), [(0, vec![1])]);
    assert_eq!(session.cancel_query(), "KILL QUERY 7");
    let mut session = greeted(Tls::Off, ALL, CACHING_SHA2);
    events(&mut session, &packets(2, &[ok(0, 0)]));
    assert!(matches!(fails(&mut session, &packets(1, &[error(1193)])), Error::Server(_)));
}

#[test]
fn the_server_can_ask_for_another_proof() {
    let switch = |plugin: &str, nonce: &[u8]| packets(2, &[[&[0xFE], plugin.as_bytes(), &[0], nonce].concat()]);
    let mut session = greeted(Tls::Off, ALL, "auth_gssapi_client");
    assert!(sent(&mut session)[0].1.ends_with(b"caching_sha2_password\0"));
    let other = [7; 20];
    assert!(events(&mut session, &switch(NATIVE, &[&other[..], &[0]].concat())).is_empty());
    assert_eq!(sent(&mut session), [(3, proof(NATIVE, "secret", &other).expect("a proof"))]);
    assert_eq!(fails(&mut session, &packets(4, &[vec![1, 3]])), Error::Malformed, "of the other one");
    for (plugin, nonce, expected) in [
        ("mysql_clear_password", &[][..], Error::UnknownAuth("mysql_clear_password".into())),
        ("client_ed25519", &[1; 32], Error::UnknownAuth("client_ed25519".into())),
        (NATIVE, &[1; 19], Error::Malformed),
    ] {
        assert_eq!(fails(&mut greeted(Tls::Off, ALL, NATIVE), &switch(plugin, nonce)), expected);
    }
}

#[test]
fn a_password_is_never_seen_on_the_way() {
    let mut session = greeted(Tls::Prefer, ALL & !SSL, CACHING_SHA2);
    session.take_output();
    assert_eq!(fails(&mut session, &packets(2, &[vec![1, 4]])), Error::PasswordNeedsTls);
    assert!(session.take_output().is_empty());
}

#[test]
fn a_server_that_does_not_go_on() {
    let refused = [&[0xFF, 0x10, 0x04][..], b"Too many connections"].concat();
    let Error::Server(reason) = fails(&mut Session::new(config(Tls::Off)), &packets(0, &[refused])) else {
        panic!("another error")
    };
    assert_eq!((reason.number, reason.code.as_str(), reason.message.as_str()), (1040, "HY000", "Too many connections"));
    let denied = fails(&mut greeted(Tls::Off, ALL, NATIVE), &packets(2, &[error(1045)]));
    assert_eq!(denied.to_string(), "it failed (1045, 42000)");
    for bit in [9, 13, 15, 19, 24] {
        assert_eq!(
            fails(&mut Session::new(config(Tls::Off)), &packets(0, &[greeting(ALL & !(1 << bit), NATIVE)])),
            Error::OldServer
        );
    }
    assert_eq!(fails(&mut Session::new(config(Tls::Off)), &packets(0, &[vec![9]])), Error::OldServer);
    let whole = greeting(ALL, "");
    for length in 0..whole.len() - 1 {
        assert_eq!(
            fails(&mut Session::new(config(Tls::Off)), &packets(0, &[whole[..length].to_vec()])),
            Error::Malformed,
            "{length}"
        );
    }
    for wrong in [vec![], vec![2], vec![1, 5], vec![0], vec![0xFF, 1]] {
        assert_eq!(fails(&mut greeted(Tls::Off, ALL, CACHING_SHA2), &packets(2, &[wrong])), Error::Malformed);
    }
}

#[test]
fn every_error_has_its_text() {
    for (error, text) in [
        (Error::TlsRequired, "the server of MySQL has no TLS, and the options ask for it"),
        (Error::OldServer, "the server is older than MySQL 5.7 and MariaDB 10.2"),
        (Error::UnknownAuth("x".into()), "the server of MySQL asks for the password with \"x\""),
        (Error::PasswordNeedsTls, "the server of MySQL asks for the password as it is, which needs TLS"),
        (Error::Malformed, "the server sent bytes that are not of the protocol of MySQL"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
