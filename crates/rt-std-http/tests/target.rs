//! The one form of the target of a request, which the paths of the server, the rules of the project and the program read.

use rt_http_proto::http1::Request;
use rt_std_http::target::settle;

/// The target and the hosts of a request for `target` that came to `a.test`.
fn settled(target: &str) -> Result<(String, Vec<String>), u16> {
    let mut request = Request::new("GET", target).header("Host", "a.test").header("X-One", "1");
    settle(&mut request)?;
    let hosts = request.headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("host"));
    let hosts = hosts.map(|(_, host)| host.clone()).collect();
    Ok((request.target, hosts))
}

fn path(target: &str) -> String {
    settled(target).expect("a right target").0
}

#[test]
fn a_path_is_the_one_that_the_program_sees() {
    for (target, expected) in [
        ("/x/../_rt/fn", "/_rt/fn"),
        ("/./_rt/fn", "/_rt/fn"),
        ("/%2e/_rt/fn", "/_rt/fn"),
        ("/x/.%2E/_rt/fn", "/_rt/fn"),
        ("/_rt\\fn", "/_rt/fn"),
        ("/_rt/fn#x", "/_rt/fn"),
        ("/_rt/fn#x?y", "/_rt/fn"),
        ("/a/..?b=/../c", "/?b=/../c"),
    ] {
        assert_eq!(path(target), expected, "{target}");
    }
}

#[test]
fn a_target_in_its_form_stays_as_it_came() {
    for target in ["/", "*", "//x", "/a?b=c", "/a%20b/c.d", "/a?", "/a/.well-known/x", "/a?b=../c"] {
        assert_eq!(settled(target), Ok((target.to_owned(), vec!["a.test".to_owned()])), "{target}");
    }
}

#[test]
fn a_whole_url_says_the_host_and_the_path() {
    for (target, expected, host) in [
        ("http://b.test/_rt/fn?x=1", "/_rt/fn?x=1", "b.test"),
        ("HTTP://B.test:8080", "/", "b.test:8080"),
        ("https://b.test/x/../y", "/y", "b.test"),
        ("http://[::1]:3000//x", "//x", "[::1]:3000"),
    ] {
        assert_eq!(settled(target), Ok((expected.to_owned(), vec![host.to_owned()])), "{target}");
    }
}

#[test]
fn a_whole_url_gives_a_host_to_a_request_without_one() {
    let mut request = Request::new("GET", "http://b.test/a");
    assert_eq!(settle(&mut request), Ok(()));
    assert_eq!(request.headers, [("Host".to_owned(), "b.test".to_owned())]);
}

#[test]
fn a_target_that_is_no_path_nor_url_is_refused() {
    for target in ["x", "ftp://b.test/", "http://u:p@b.test/", "http://", "b.test:80"] {
        assert_eq!(settled(target), Err(400), "{target}");
    }
    // The answer to `CONNECT` says that there are no tunnels.
    let mut request = Request::new("CONNECT", "b.test:443");
    assert_eq!((settle(&mut request), request.target.as_str()), (Ok(()), "b.test:443"));
}
