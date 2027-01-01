//! `rt:sql` against the servers of `compose.yaml`: the same program gets the same answers from every database.

#![cfg(target_os = "linux")]

use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const DATABASES: [&str; 4] = ["postgres", "mysql", "mariadb", "sqlite"];

static PROGRAM: LazyLock<std::path::PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("databases", &folder.join("databases"))
});

/// What the program saw in each of `databases`, one after another: the checks have tables with the same names.
fn check(databases: &[&str], name: &str, expected: &str) {
    let server = Server::start(&PROGRAM, &[("RT_CORES", "1")]);
    for database in databases {
        let answer = Client::connect(server.address).get(&format!("/{database}/{name}"));
        assert_eq!((answer.status, answer.body.as_str()), (200, expected), "{database}");
    }
}

/// All in one test, because the tables of a check are those of the others.
#[test]
fn every_database_answers_alike() {
    let queries = "inserted 1\ninserted 2\n1 Ana 1.5\n2 Eva'; -- null\n3 日本 🎉 null\npieces 日本 🎉\nempty 1 3\nupdated 1\n\
                   nobody true\nmany 600\nlast 1";
    check(&DATABASES, "queries", queries);
    let types = "true\n-7\n9223372036854775807\n0.1\n-12.5000\n\"ñ\\n\"\n6162\n2026-12-29T10:20:30.123456Z\n2024-02-29\n\
                 01:02:03\n1980-12-31T23:59:59.5\nMayor 1 2.5\nnull";
    check(&DATABASES, "types", types);
    check(&DATABASES, "streams", "1000 499500\n15\n1000");
    check(&DATABASES, "transactions", "Error: no 1\nERR_SQL_QUERY\n2\n2");
    let errors = "ERR_SQL_QUERY\nERR_SQL_NO_ROWS\nERR_SQL_DECODE\nERR_SQL_DECODE\nERR_SQL_QUERY\nERR_SQL_QUERY\n1";
    check(&DATABASES, "errors", errors);
    check(&DATABASES, "pool", "1 1 0 1\nERR_SQL_CLOSED");
    check(&["postgres", "mysql", "mariadb"], "deadlock", "3 attempts\n2 2 2");
    check(&["postgres"], "swallowed", "seen\nERR_SQL_QUERY 23505\n0");
    let migrations = "2\n0001_homes=true 0002_street=true\n0002_street 0001_homes\n0001_homes\nERR_MIGRATION_CHANGED";
    check(&DATABASES, "migrations", migrations);
    let sessions = "nobody\nñ '\\\nnobody ñ '\\\nnobody\ntrue true false\nfirst\nnull null\n\
                    ERR_PASSKEY_CEREMONY ERR_PASSKEY_RESPONSE\nERR_PASSKEY_RESPONSE";
    check(&DATABASES, "sessions", sessions);
    check(&["postgres"], "copies", "in 5000\nout 5000 5000 null\nERR_SQL_QUERY 23505 items_pkey\nleft 5000");
    check(&["postgres"], "listens", "orders it's 1\norders end");
}

/// A client that leaves in the middle of a query: the program gets an error, the server of the database stops, and the
/// connection has its place back.
#[test]
fn a_query_stops_when_its_client_leaves() {
    let server = Server::start(&PROGRAM, &[("RT_CORES", "1")]);
    for database in ["postgres", "mysql", "mariadb"] {
        let mut leaves = TcpStream::connect(server.address).expect("the server");
        let request = format!("GET /{database}/sleeps HTTP/1.1\r\nHost: localhost\r\n\r\n");
        leaves.write_all(request.as_bytes()).expect("the server");
        // The query has to run before its client leaves.
        std::thread::sleep(Duration::from_millis(1500));
        leaves.shutdown(Shutdown::Both).expect("the connection");
        let answer = Client::connect(server.address).get(&format!("/{database}/left"));
        let expected = "AbortError: The client has left\n0 running\n0 in use";
        assert_eq!((answer.status, answer.body.as_str()), (200, expected), "{database}");
    }
}
