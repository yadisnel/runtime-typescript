//! The libraries that speak to a service, against the servers of `compose.yaml`: Redis, Valkey, a cluster, a Sentinel and
//! NATS (037), and storage that speaks S3 (051).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

static PROGRAM: LazyLock<std::path::PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("services", &folder.join("services"))
});

/// What the program saw in `service`, a check after another, against what it has to see.
fn check(service: &str, checks: &[(&str, &str)]) {
    let server = Server::start(&PROGRAM, &[("RT_CORES", "1")]);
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
const USERS: &str = "yes ERR_REDIS_REPLY NOPERM\nERR_REDIS_REPLY NOPERM\nERR_REDIS_REPLY WRONGPASS\n1 null";

// covers 037/FR-001, 037/FR-002, 037/FR-006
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
        ];
        check(service, &checks);
    }
}

// covers 037/FR-002
#[test]
fn a_cluster_is_followed_while_a_slot_moves() {
    check("redis-cluster", &[("all", "true\ntrue\nundefined 12\n1 OK 2\n1 2,2\n2 2\n3\nOK back")]);
}

// covers 037/FR-002
#[test]
fn the_new_master_gets_the_writes_after_a_failover() {
    check("redis-sentinel", &[("all", "OK 0\nOK\ntrue OK after 0")]);
}

// covers 037/FR-001, 037/FR-005, 037/FR-006
#[test]
fn nats_and_its_streams_and_buckets() {
    let doubled: Vec<String> = (0..20).map(|number| (number * 2).to_string()).collect();
    let requests = format!("8\n{}\nERR_NATS_NO_RESPONDERS\nERR_NATS_TIMEOUT\ntrue", doubled.join(" "));
    let jetstream = "ORDERS 0 0\nERR_NATS_JETSTREAM\nORDERS 1 false 1 true\nERR_NATS_JETSTREAM\n\
                     ERR_NATS_NO_RESPONDERS\none 1 1\none 1 2\nthree 3 1\nleft 0\nconsumed 303\nERR_NATS_JETSTREAM";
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

// covers 051/FR-002, 051/FR-003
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
