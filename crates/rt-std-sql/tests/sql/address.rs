//! The addresses of the servers.

use std::time::Duration;

use rt_std_sql::address::{Address, Kind};
use rt_std_sql::postgres::session::Tls;

fn read(text: &str) -> Address {
    Address::parse(text).unwrap_or_else(|failure| panic!("{failure:?}"))
}

fn refused(text: &str) -> String {
    let failure = Address::parse(text).expect_err("a failure");
    assert_eq!(failure.code, "ERR_SQL_DATABASE");
    failure.message
}

#[test]
fn an_address_says_all_that_a_connection_needs() {
    let address = read(
        "postgresql://ana:p%40ss%3A@db.example.com:6432/my%20shop?sslmode=require&connect_timeout=3\
         &application_name=a+b",
    );
    let expected = Address {
        kind: Kind::Postgres,
        host: "db.example.com".into(),
        port: 6432,
        user: "ana".into(),
        password: Some("p@ss:".into()),
        database: Some("my shop".into()),
        parameters: vec![("application_name".into(), "a+b".into())],
        tls: Some(Tls::Require),
        connect_timeout: Some(Duration::from_secs(3)),
    };
    assert_eq!(address, expected);
}

#[test]
fn what_an_address_does_not_say_has_a_value() {
    let address = read("postgres://ana@");
    assert_eq!(
        (address.host.as_str(), address.port, address.password, address.database),
        ("localhost", 5432, None, None)
    );
    assert_eq!((address.tls, address.connect_timeout), (None, None));
    let address = read("mysql://root:@[::1]/");
    assert_eq!((address.kind, address.host.as_str(), address.port), (Kind::MySql, "::1", 3306));
    assert_eq!((address.password.as_deref(), address.database), (Some(""), None));
    assert_eq!((read("mariadb://a@[::1]:1").port, read("MYSQL://a@b:7").port), (1, 7));
}

#[test]
fn the_last_at_sign_ends_the_password() {
    let address = read("mysql://ana:a@b@host/db");
    assert_eq!((address.password.as_deref(), address.host.as_str()), (Some("a@b"), "host"));
}

#[test]
fn the_modes_of_tls_have_their_names() {
    let modes = [
        ("disable", Tls::Off),
        ("allow", Tls::Prefer),
        ("prefer", Tls::Prefer),
        ("require", Tls::Require),
        ("verify-ca", Tls::Require),
        ("verify-full", Tls::Require),
    ];
    for (name, tls) in modes {
        assert_eq!(read(&format!("postgres://a@b/?sslmode={name}")).tls, Some(tls), "{name}");
    }
    let modes =
        [("DISABLED", Tls::Off), ("PREFERRED", Tls::Prefer), ("REQUIRED", Tls::Require), ("VERIFY_CA", Tls::Require)];
    for (name, tls) in modes {
        assert_eq!(read(&format!("mysql://a@b/?ssl-mode={name}")).tls, Some(tls), "{name}");
    }
}

#[test]
fn an_address_that_is_wrong_says_why_without_its_password() {
    let cases = [
        ("secret", "the address of a database starts with postgres:// or mysql://"),
        ("http://ana:secret@host", "the address of a database starts with postgres:// or mysql://"),
        ("postgres://host/secret", "the address of the database has no user"),
        ("postgres://:secret@host", "the address of the database has no user"),
        ("postgres://ana:secret@host:70000", "the address of the database has a port that is not a number up to 65535"),
        ("postgres://ana:secret@host:0", "the address of the database has a port that is not a number up to 65535"),
        ("postgres://ana:secret@[::1", "the address of the database has no host that can be read"),
        ("postgres://ana:secret@[::1]x", "the address of the database has no host that can be read"),
        ("postgres://ana:secret@%2Fvar%2Frun", "the address of the database has no host that can be read"),
        ("postgres://ana:secret%4@host", "the address of the database has a % without its two digits"),
        ("postgres://ana:secret%ff@host", "the address of the database has a % without its two digits"),
        (
            "postgres://ana:secret@host?sslmode=yes",
            "the address of the database has a value of sslmode that there is not",
        ),
        ("mysql://ana:secret@host?a=secret", "the address of a MySQL database has no parameter \"a\""),
        (
            "postgres://a@b?connect_timeout=x",
            "the address of the database has a value of connect_timeout that there is not",
        ),
    ];
    for (address, message) in cases {
        assert_eq!(refused(address), message, "{address}");
    }
}
