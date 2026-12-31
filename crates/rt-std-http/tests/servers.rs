//! What the code of a program says of the servers that it starts.

use std::rc::Rc;

use rt_abi::calls::{Answer, Asked};
use rt_abi::request_entry::{Exchange, Received, rt_request_taken};
use rt_abi::turns::Owner;
use rt_std_http::drain::Drain;
use rt_std_http::request::now;
use rt_std_http::servers::{Http2, Own, Wanted, has};

const LISTEN: i64 = 41;
const SERVER_OF: i64 = 43;
/// The numbers of a server without options.
const USUAL: [i64; 9] = [-1, -1, 1, -1, -1, -1, -1, -1, -1];

fn listen(numbers: &[i64], has_proxies: bool, texts: &[&str]) -> Asked {
    let texts = texts.iter().map(|text| (*text).to_owned()).collect();
    let numbers = numbers.iter().copied().chain([i64::from(has_proxies)]).collect();
    Asked { operation: LISTEN, numbers, texts, ..Asked::default() }
}

fn wanted(asked: Asked) -> Wanted {
    Wanted::read(&mut asked.arguments()).expect("options that are right")
}

#[test]
fn what_is_not_given_is_as_the_project_says() {
    let read = wanted(listen(&USUAL, false, &[""]));
    assert_eq!((read.port, read.tls, read.http2, read.host), (None, None, Http2::WithTls, None));
    assert_eq!(read.proxies, None);
    assert_eq!(read.limit("limits.body"), None);
}

#[test]
fn a_server_has_its_own_place_and_limits() {
    let numbers = [0, 3, 2, 16, 17, 18, 19_000, 19_001, 1];
    let read = wanted(listen(&numbers, true, &["::1", "10.0.0.0/8"]));
    assert_eq!((read.port, read.tls, read.http2), (Some(0), Some(3), Http2::InPlainText));
    assert_eq!(read.host.map(|host| host.to_string()), Some("::1".to_owned()));
    let keys = ["body", "headers", "header_count", "header_timeout", "idle_timeout", "request_timeout"];
    let limits = keys.map(|key| read.limit(&format!("limits.{key}")));
    assert_eq!(limits, [16, 17, 18, 19, 20, 1].map(Some));
    assert_eq!(read.limit("shutdown.drain"), None, "it is no option");
    assert!(read.proxies.expect("its proxies").has("10.1.2.3".parse().expect("an address")));
}

#[test]
fn a_list_without_proxies_trusts_nobody() {
    let read = wanted(listen(&USUAL, true, &[""]));
    assert!(!read.proxies.expect("a list").has("10.1.2.3".parse().expect("an address")));
}

#[test]
fn a_wrong_option_has_its_code() {
    for texts in [&["localhost"][..], &["", "10.0.0.0/33"], &["", "::1/8", "proxy"]] {
        let failed = now(listen(&USUAL, texts.len() > 1, texts)).expect_err("a wrong option");
        assert_eq!(failed.texts[1..], ["ERR_SERVE_OPTIONS", "listen"], "{texts:?}");
        assert!(failed.texts[0].contains(texts[texts.len() - 1]), "{failed:?}");
    }
}

#[test]
fn a_request_knows_its_server() {
    let of = |id| now(Asked { operation: SERVER_OF, numbers: vec![id], ..Asked::default() });
    let exchange = Exchange::new(Received::default(), Owner::request());
    exchange.offer();
    let id = rt_request_taken();
    let number = |answer: Result<Answer, Answer>| answer.expect("a number").numbers;
    assert_eq!(number(of(id)), [0], "the one of `src/main.ts`");
    exchange.keep(Rc::new(Own { number: 7, body: 16, drain: Rc::new(Drain::default()) }));
    assert_eq!(number(of(id)), [7]);
}

#[test]
fn the_operations_of_others_are_not_here() {
    let is_here = |operation| has(&Asked { operation, ..Asked::default() });
    assert_eq!([40, 41, 42, 43, 44].map(is_here), [false, true, true, true, false]);
}
