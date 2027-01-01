//! The libraries that speak to a service, against the servers of `compose.yaml`: Redis, Valkey, a cluster, a Sentinel and
//! NATS, storage that speaks S3, a server of mail, and an issuer of `OpenID` Connect.

#![cfg(target_os = "linux")]

use std::io;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs as _};
use std::path::Path;
use std::sync::LazyLock;
use std::thread::sleep;
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::figures::{missing, promised};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_x509::PrivateKey;

#[path = "../../crates/rt-std-mail/tests/mail/verifier.rs"]
mod verifier;

static PROGRAM: LazyLock<std::path::PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("services", &folder.join("services"))
});

/// What the program saw in `service`, a check after another, against what it has to see.
fn check(service: &str, checks: &[(&str, &str)]) {
    check_with(&[], service, checks);
}

/// [`check`] with more variables of the environment.
fn check_with(variables: &[(&str, &str)], service: &str, checks: &[(&str, &str)]) {
    let server = Server::start(&PROGRAM, &[&[("RT_CORES", "1")], variables].concat());
    let differs = |(name, expected): &(&str, &str)| {
        let answer = Client::connect(server.address).get(&format!("/{service}/{name}"));
        let is_right = (answer.status, answer.body.as_str()) == (200, *expected);
        (!is_right).then(|| format!("{service} {name}: {}\n{}", answer.status, answer.body))
    };
    let different: Vec<String> = checks.iter().filter_map(differs).collect();
    assert!(different.is_empty(), "{}", different.join("\n\n"));
}

const STRINGS: &str = "PONG\nOK \"ñ\\r\\n\" null\n000d0aff\nnull null\nñ\r\n new\ntrue null true\ntrue false\nnull\n\
                       1 9007199254740994 9007199254740993\n1,,2\n2 1\ntrue";
const COLLECTIONS: &str = "2 2 null\n5 1 one,5\n2 3 3\nabc\nac null\nl,b null\nlater,came\n2 1 a\ntrue false\n\
                           3 low,mid,high\n[[\"high\",3],[\"mid\",2]]\nmid,high 1.5 null\n1.75 1\nscanned 300";
const STREAMS: &str = "1-1\n\
     [{\"stream\":\"log\",\"entries\":[{\"id\":\"1-1\",\"fields\":[[\"a\",\"1\"],[\"b\",\"2\"]]}]}]\n[]\n\
     [{\"stream\":\"log\",\"entries\":[{\"id\":\"1-1\",\"fields\":[[\"a\",\"1\"],[\"b\",\"2\"]]},\
     {\"id\":\"2-1\",\"fields\":[[\"a\",\"3\"]]}]}]\n\
     1 [{\"stream\":\"log\",\"entries\":[{\"id\":\"2-1\",\"fields\":[[\"a\",\"3\"]]}]}]";
const TOGETHER: &str = "[k v 7 null]\n2 5\n9\n[OK 2 ERR_REDIS_REPLY 2]\n[OK 2]\n2 null 9\n[10] 10\n1000 1000";
const PUBLISHED: &str = "to 1\nnews: one\nother: ñ\nn* news: two";
const ERRORS: &str = "ERR_REDIS_REPLY ERR\nERR_REDIS_REPLY WRONGTYPE\nERR_REDIS_REPLY ERR\nERR_REDIS_REPLY ERR\n\
                      ERR_REDIS_COMMAND SUBSCRIBE\nx\nx";
const FIGURES: &str = "rt_redis_commands_total{command=\"INCR\"} 3\n\
                       rt_redis_command_duration_seconds_count{command=\"INCR\"} 3\n\
                       rt_redis_commands_total{command=\"LPUSH\"} 1\n\
                       rt_redis_errors_total{command=\"LPUSH\"} 1";
const SESSIONS: &str = "nobody\nñ '\\\nnobody ñ '\\\nnobody\ntrue true false\nfirst\nnull null\n\
                        ERR_PASSKEY_CEREMONY ERR_PASSKEY_RESPONSE\nERR_PASSKEY_RESPONSE";
const USERS: &str = "yes ERR_REDIS_REPLY NOPERM\nERR_REDIS_REPLY NOPERM\nERR_REDIS_REPLY WRONGPASS\n1 null";

#[test]
fn redis_and_valkey_answer_alike() {
    for service in ["redis", "valkey"] {
        let checks = [
            ("strings", STRINGS),
            ("collections", COLLECTIONS),
            ("streams", STREAMS),
            ("together", TOGETHER),
            ("published", PUBLISHED),
            ("errors", ERRORS),
            ("figures", FIGURES),
            ("users", USERS),
            ("sessions", SESSIONS),
        ];
        check(service, &checks);
    }
}

#[test]
fn the_metrics_of_redis_and_of_nats_are_in_what_the_server_answers() {
    let server = Server::start(&PROGRAM, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    for service in ["redis", "nats"] {
        assert_eq!(client.get(&format!("/{service}/figures")).status, 200, "{service}");
    }
    let text = client.get("/_rt/metrics").body;
    let mut promised = promised();
    promised.retain(|(name, _)| ["rt_redis_", "rt_nats_"].iter().any(|own| name.starts_with(own)));
    assert_eq!(promised.len(), 6, "{promised:?}");
    assert_eq!(missing(&text, &promised), [""; 0], "{text}");
    for line in [r#"rt_redis_commands_total{command="INCR"} 3"#, r#"rt_nats_errors_total{operation="request"} 1"#] {
        assert!(text.lines().any(|own| own == line), "no line is {line}: {text}");
    }
}

#[test]
fn a_topic_reaches_the_web_sockets_of_three_processes() {
    for server in ["redis://redis:6379", "nats://nats:4222"] {
        let shared = [("RT_CORES", "1"), ("TOPICS_SERVER", server)];
        let others = [Server::start(&PROGRAM, &shared), Server::start(&PROGRAM, &shared)];
        let peers = others.each_ref().map(|other| other.address.to_string()).join(",");
        check_with(&[shared[1], ("TOPICS_PEERS", &peers)], "topics", &[("room", "joined ñ 00ff\njoined ñ 00ff")]);
    }
}

#[test]
fn a_cluster_is_followed_while_a_slot_moves() {
    check("redis-cluster", &[("all", "true\ntrue\nundefined 12\n1 OK 2\n1 2,2\n2 2\n3\nOK back")]);
}

#[test]
fn the_new_master_gets_the_writes_after_a_failover() {
    check("redis-sentinel", &[("all", "OK 0\nOK\ntrue OK after 0")]);
}

#[test]
fn nats_and_its_streams_and_buckets() {
    let doubled: Vec<String> = (0..20).map(|number| (number * 2).to_string()).collect();
    let requests = format!("8\n{}\nERR_NATS_NO_RESPONDERS\nETIMEDOUT\ntrue", doubled.join(" "));
    let jetstream = "ORDERS 0 0\nERR_NATS_JETSTREAM\nORDERS 1 false 1 true\nERR_NATS_JETSTREAM\n\
                     ERR_NATS_NO_RESPONDERS\none 1 1\none 1 2\nthree 3 1\nleft 0\nconsumed 303\nagain left 2\nERR_NATS_JETSTREAM";
    let figures = "rt_nats_messages_total{operation=\"publish\"} 2\n\
                   rt_nats_messages_total{operation=\"receive\"} 2\n\
                   rt_nats_messages_total{operation=\"request\"} 1\n\
                   rt_nats_errors_total{operation=\"request\"} 1\n\
                   rt_nats_request_duration_seconds_count{operation=\"request\"} 1";
    let checks = [
        ("messages", "news.one \"ñ\\r\\n\" null 000d0aff\n7 a, b answers\ntrue"),
        ("requests", requests.as_str()),
        ("queues", "200 true\nERR_NATS_CLOSED"),
        ("jetstream", jetstream),
        ("buckets", "null 1 2\n2 2\nnull 3\nnull 4\nnull 6\na=3 b=again c.d=new a=deleted"),
        ("figures", figures),
    ];
    check("nats", &checks);
}

#[test]
fn storage_that_speaks_s3() {
    let objects = "o/one.txt | 5 | text/plain | no-store | owner=ana | true | false\ntrue\nhello\nell\nodd\nodd\n\
                   o/copy ñ o/one.txt o/ñ a+b/é%20&=?.txt\no/copy ñ o/one.txt o/ñ a+b/\nempty: 0\nnull null\nleft: ";
    let checks = [
        ("objects", objects),
        ("parts", "12582912 true\nError: the end of the source\np/large"),
        ("pages", "true\nleft: "),
        ("signed", "403 403\n200\nhello\n403\n204\n400\n403\n403\n12345678\ns/a b.txt s/form"),
        ("refused", "ERR_STORAGE_DENIED\nERR_STORAGE_NOT_FOUND\nERR_STORAGE_NOT_FOUND"),
    ];
    check("minio", &checks);
}

/// What the server of mail `host` answers in its API.
fn mail_api(host: &str, path: &str) -> String {
    let address: SocketAddr = (host, 8025).to_socket_addrs().expect("an address").next().expect("an address");
    let answer = Client::connect(address).get(path);
    assert_eq!(answer.status, 200, "{path}: {}", answer.body);
    answer.body
}

/// Sends the message of the program with TLS, and reads what the server got.
fn a_signed_message_arrives(host: &str, check: &str, key: &str, expected: &str) {
    let variables = [("MAIL_CA", include_str!("../mailpit/cert.pem")), ("DKIM_KEY", key)];
    check_with(&variables, host, &[(check, expected)]);
    let summary = mail_api(host, "/api/v1/message/latest");
    for part in [
        "\"From\":{\"Name\":\"Ops Ñ\",\"Address\":\"ops@a.example\"}",
        "{\"Name\":\"Ana\",\"Address\":\"ana@b.example\"},{\"Name\":\"\",\"Address\":\"nobody@c.example\"}",
        "\"Cc\":[{\"Name\":\"\",\"Address\":\"eva@b.example\"}]",
        "\"ReplyTo\":[{\"Name\":\"\",\"Address\":\"help@a.example\"}]",
        "\"Subject\":\"Año nuevo, a subject that is long enough for more than one line of the headers: ☀☀☀\"",
        "\"Text\":\"Hello, Ñ.\\r\\n.\\r\\n..two dots",
        "\\u003cp\\u003eHello, \\u003cb\\u003eÑ\\u003c/b\\u003e\\u003cimg src=\\\"cid:logo\\\"\\u003e",
        "\"FileName\":\"datos ñ.bin\",\"ContentType\":\"application/octet-stream\"",
        // The digest of the bytes from 0 to 255.
        "40aff2e9d2d8922e47afd4648e6967497158785fbd1da870e7110266bf944880",
        "\"FileName\":\"logo.png\",\"ContentType\":\"image/png\",\"ContentID\":\"logo\",\"Size\":3",
    ] {
        assert!(summary.contains(part), "{part}\nis not in\n{summary}");
    }
    let raw = mail_api(host, "/api/v1/message/latest/raw");
    let public = PrivateKey::from_pem(key, None).expect("a key").public_key();
    assert!(verifier::verifies(&raw, 0, &public), "{raw}");
    let head = raw.split_once("\r\n\r\n").expect("the headers").0;
    let own = &head[head.find("DKIM-Signature").expect("the signature")..];
    assert!(!own.contains("hidden@b.example"), "{own}");
}

#[test]
fn a_message_goes_with_starttls_and_its_signature_verifies() {
    let expected = "[ana@b.example eva@b.example hidden@b.example] [nobody@c.example]\nin\n\
                    ERR_SMTP_REFUSED 535 false\nERR_TLS_CERT 0 false";
    let key = include_str!("../../crates/rt-x509/tests/data/openssl/ed25519.pem");
    a_signed_message_arrives("mailpit-starttls", "starttls", key, expected);
}

#[test]
fn a_message_goes_with_tls_from_the_start_and_its_signature_verifies() {
    // This server takes any password and any recipient.
    let expected = "[ana@b.example nobody@c.example eva@b.example hidden@b.example] []\nin\nin\nERR_TLS_CERT 0 false";
    let key = include_str!("../../crates/rt-std-mail/tests/mail/data/rfc8463_rsa.pem");
    a_signed_message_arrives("mailpit-tls", "tls", key, expected);
}

#[test]
fn without_tls_only_when_asked_and_a_thousand_messages_at_once() {
    let host = "mailpit";
    check(host, &[("plain", "ERR_SMTP_TLS_REQUIRED 0 false\nin"), ("many", "1000 sent\nin time")]);
    let first = mail_api(host, "/api/v1/messages?limit=1");
    assert!(first.contains("\"total\":1000"), "{first}");
    // The queue sends after the answer, so the server goes on until the message has come.
    let server = Server::start(&PROGRAM, &[("RT_CORES", "1")]);
    let answer = Client::connect(server.address).get("/mailpit/queued");
    assert_eq!((answer.status, answer.body.as_str()), (200, "left"));
    let has_come = || mail_api(host, "/api/v1/message/latest").contains("\"Subject\":\"from the queue\"");
    assert!(
        (0..50).any(|_| has_come() || {
            sleep(Duration::from_millis(100));
            false
        }),
        "the message of the queue"
    );
}

/// Takes the connections of `port` in this machine to the same port of `host`, until the test ends.
fn forward(port: u16, host: &'static str) {
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port is free");
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let server = TcpStream::connect((host, port)).expect("the server takes the connection");
            let ends = [(&client, &server), (&server, &client)];
            for (from, to) in ends.map(|(from, to)| (from.try_clone(), to.try_clone())) {
                let (mut from, mut to) = (from.expect("a copy"), to.expect("a copy"));
                std::thread::spawn(move || {
                    // Either end may leave when it likes; the other one gets to know it.
                    let _ = io::copy(&mut from, &mut to);
                    let _ = to.shutdown(Shutdown::Write);
                });
            }
        }
    });
}

#[test]
fn somebody_signs_in_with_an_issuer_of_openid_connect() {
    forward(5556, "dex");
    let expected = "ana@example.com ana rt true\ntrue true\nERR_OAUTH_PROVIDER invalid_grant\nnull\n\
                    ERR_OAUTH_STATE -\nERR_OAUTH_PROVIDER invalid_client";
    check("dex", &[("all", expected)]);
}
