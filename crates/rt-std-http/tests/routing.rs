//! The redirects, the rewrites and the form of the paths.

use rt_http_proto::http1::Request;
use rt_std_http::routing::{Found, Routing, Target};

const RULES: &str = "permanent\u{1f}/blog/:slug\u{1f}/posts/:slug\u{1f}host\u{1d}old.example.com\u{1e}\
                     temporary\u{1f}/docs/:path*\u{1f}https://docs.example.com/:path*?from=:path*#top\u{1e}\
                     temporary\u{1f}/go/:path*\u{1f}/:path*\u{1e}\
                     temporary\u{1f}/shop\u{1f}/new-shop\u{1f}cookie\u{1d}beta\u{1d}1\u{1f}query\u{1d}v\u{1e}\
                     temporary\u{1f}/page\u{1f}/mobile\u{1f}header\u{1d}X-Device\u{1d}phone\u{1f}header\u{1d}Accept\u{1e}\
                     rewrite\u{1f}/api/:version/users\u{1f}/users?api=:version\u{1e}\
                     temporary\u{1f}/slash\u{1f}/slash/\u{1e}\
                     temporary\u{1f}/folder/\u{1f}/other\u{1e}\
                     temporary\u{1f}/year\u{1f}/new\u{1f}cookie\u{1d}of\u{1d}ñ\u{1e}\
                     wrong\u{1f}/a\u{1f}/b";

fn routing(base_path: &str, trailing_slash: &str) -> Routing {
    let (base_path, trailing_slash) = (base_path.to_owned(), trailing_slash.to_owned());
    Routing::of(|key| match key {
        "routing.base_path" => Some(&*base_path),
        "routing.trailing_slash" => Some(&*trailing_slash),
        "routing.rules" => Some(RULES),
        _ => None,
    })
}

/// What a request finds: `status location`, the URL in another server, or the target that the program gets.
fn found(routing: &Routing, target: &str, headers: &[(&str, &str)]) -> String {
    found_at(routing, target, headers, None)
}

/// The same when a trusted proxy says the host `host`.
fn found_at(routing: &Routing, target: &str, headers: &[(&str, &str)], host: Option<&str>) -> String {
    let mut request =
        headers.iter().fold(Request::new("GET", target), |request, (name, value)| request.header(name, value));
    match routing.apply(&mut request, host) {
        Found::Answer(answer) => {
            let location = answer.headers.iter().find(|(name, _)| name == "Location");
            format!("{} {}", answer.status, location.map_or("", |(_, value)| value))
        }
        Found::Elsewhere(Target { is_tls, host, port, path }) => {
            format!("{} {host} {port} {path}", if is_tls { "https" } else { "http" })
        }
        Found::Program => request.target,
    }
}

#[test]
fn a_rule_sends_a_path_with_its_parameters() {
    let routing = routing("", "");
    let to = |target| found(&routing, target, &[]);
    assert_eq!(to("/docs/a/b?x=1"), "307 https://docs.example.com/a/b?from=a/b&x=1#top");
    assert_eq!(to("/docs"), "307 https://docs.example.com/?from=#top");
    assert_eq!(to("/go/here"), "307 /here");
    assert_eq!(to("/api/v1/users"), "/users?api=v1");
    assert_eq!(to("/api/v1/users?q=a"), "/users?api=v1&q=a");
    for own in ["/", "/other?x=/docs/1", "/api/v1/users/2", "/api//users", "/a", "*", "http://a/docs/1"] {
        assert_eq!(to(own), own);
    }
}

#[test]
fn a_rule_with_conditions_is_for_the_requests_that_hold_them_all() {
    let routing = routing("", "");
    assert_eq!(found(&routing, "/blog/one", &[("Host", "OLD.example.com:8080")]), "308 /posts/one");
    assert_eq!(found(&routing, "/blog/one", &[("Host", "example.com")]), "/blog/one");
    assert_eq!(found(&routing, "/shop?v=2", &[("Cookie", "a=b; beta=1")]), "307 /new-shop?v=2");
    assert_eq!(found(&routing, "/shop?v", &[("Cookie", "beta=1")]), "307 /new-shop?v");
    assert_eq!(found(&routing, "/shop?v=2", &[("Cookie", "beta=2")]), "/shop?v=2");
    assert_eq!(found(&routing, "/shop", &[("Cookie", "beta=1")]), "/shop");
    assert_eq!(found(&routing, "/page", &[("x-device", "phone"), ("accept", "*/*")]), "307 /mobile");
    assert_eq!(found(&routing, "/page", &[("x-device", "desk"), ("accept", "*/*")]), "/page");
    // Each character of a header is a byte, here of UTF-8.
    assert_eq!(found(&routing, "/year", &[("Cookie", "of=\u{c3}\u{b1}")]), "307 /new");
}

#[test]
fn a_parameter_of_the_path_is_one_value_of_the_query() {
    let routing = routing("", "");
    let to = |target| found(&routing, target, &[]);
    assert_eq!(to("/api/a&admin=1/users"), "/users?api=a%26admin=1");
    assert_eq!(to("/api/a+b%20c/users?q=1"), "/users?api=a%2Bb%20c&q=1");
    assert_eq!(to("/docs/a&b"), "307 https://docs.example.com/a&b?from=a%26b#top");
}

#[test]
fn a_rule_takes_the_path_with_a_bar_at_its_end_and_without_it() {
    let any = routing("", "");
    let to = |target| found(&any, target, &[]);
    assert_eq!([to("/api/v1/users/"), to("/api/v1/users//")], ["/users?api=v1", "/api/v1/users//"]);
    assert_eq!([to("/folder"), to("/folder/")], ["307 /other"; 2]);
    assert_eq!(to("/docs/a/"), "307 https://docs.example.com/a/?from=a/#top");
    // Its destination fits its source too, and the client goes there only once.
    assert_eq!([to("/slash"), to("/slash/"), to("/slash/?x=1")], ["307 /slash/", "/slash/", "/slash/?x=1"]);
    let old = [("Host", "old.example.com")];
    assert_eq!(found(&routing("", "always"), "/blog/one/", &old), "308 /posts/one");
    assert_eq!(found(&routing("", "never"), "/folder", &[]), "307 /other");
}

#[test]
fn a_condition_reads_the_host_that_a_trusted_proxy_says() {
    let routing = routing("", "");
    let to = |own, said| found_at(&routing, "/blog/one", &[("Host", own)], said);
    assert_eq!(to("10.0.0.1:3000", Some("old.example.com:443")), "308 /posts/one");
    assert_eq!(to("old.example.com", Some("example.com")), "/blog/one");
    assert_eq!(to("old.example.com", None), "308 /posts/one");
}

#[test]
fn a_path_has_one_form_at_its_end() {
    let never = routing("", "never");
    let to = |target| found(&never, target, &[]);
    assert_eq!([to("/a/"), to("/a/b//?x=1"), to("/a"), to("/")], ["308 /a", "308 /a/b?x=1", "/a", "/"]);
    let always = routing("", "always");
    let to = |target| found(&always, target, &[]);
    assert_eq!([to("/a"), to("/a?x=1"), to("/a/"), to("/")], ["308 /a/", "308 /a/?x=1", "/a/", "/"]);
    assert_eq!(to("/style.css"), "/style.css");
    // The program chooses no form for the paths of the runtime.
    assert_eq!([to("/_rt/vitals"), to("/_rt")], ["/_rt/vitals", "308 /_rt/"]);
}

#[test]
fn a_redirect_does_not_repeat_what_the_router_of_the_browser_says() {
    let (bare, closed) = (routing("", "never"), routing("/app", "always"));
    let to = |target| found(&bare, target, &[]);
    assert_eq!(to("/a/?_rt_segments=b%2C1"), "308 /a");
    assert_eq!(to("/a/?x=1&_rt_segments=b&y=_rt_segments=2"), "308 /a?x=1&y=_rt_segments=2");
    assert_eq!(to("/docs/a?x=1&_rt_segments=b"), "307 https://docs.example.com/a?from=a&x=1#top");
    assert_eq!(to("/go/here?_rt_segments=b"), "307 /here");
    assert_eq!(found(&closed, "/app/a?_rt_segments=b", &[]), "308 /app/a/");
    // The program answers with the parts that it says.
    assert_eq!(to("/a?_rt_segments=b"), "/a?_rt_segments=b");
    assert_eq!(to("/api/v1/users?_rt_segments=b"), "/users?api=v1&_rt_segments=b");
}

#[test]
fn no_path_sends_to_another_host() {
    let never = routing("", "never");
    assert_eq!(found(&never, "//evil.example/", &[]), "308 /evil.example");
    assert_eq!(found(&never, "/\\evil.example/", &[]), "308 /evil.example");
    assert_eq!(found(&routing("", "always"), "//evil", &[]), "308 /evil/");
    let any = routing("", "");
    assert_eq!(found(&any, "/go//evil.example", &[]), "307 /evil.example");
    assert_eq!(found(&any, "/go/\\evil.example", &[]), "307 /evil.example");
    assert_eq!(found(&any, "/go/a\\b", &[]), "307 /a%5Cb");
}

#[test]
fn an_application_is_under_its_path() {
    let routing = routing("/app/", "never");
    let to = |target| found(&routing, target, &[]);
    assert_eq!([to("/app"), to("/app?x=1"), to("/app/a")], ["/", "/?x=1", "/a"]);
    assert_eq!(to("/app/a/"), "308 /app/a");
    assert_eq!(to("/app/go/here"), "307 /app/here");
    assert_eq!(to("/app/docs/a"), "307 https://docs.example.com/a?from=a#top");
    assert_eq!([to("/"), to("/apple")], ["404 ", "404 "]);
}

#[test]
fn a_server_without_rules_changes_nothing() {
    let none = Routing::of(|_| None);
    assert_eq!(none, Routing::default());
    assert_eq!(found(&none, "/a//b/?x", &[]), "/a//b/?x");
}

/// The rewrites of `rules`, each one a source and a destination.
fn elsewhere(rules: &[[&str; 2]]) -> Routing {
    let rules: Vec<String> = rules.iter().map(|[from, to]| format!("rewrite\u{1f}{from}\u{1f}{to}")).collect();
    let rules = rules.join("\u{1e}");
    Routing::of(|key| match key {
        "routing.rules" => Some(&*rules),
        "http.client.deny" => Some("10.0.0.0/8, 192.0.2.1"),
        _ => None,
    })
}

#[test]
fn a_rewrite_sends_a_request_to_another_server() {
    let routing = elsewhere(&[
        ["/docs/:path*", "https://docs.example.com/v1/:path*?from=:path*#top"],
        ["/api/:id", "http://10.0.0.1:8080/items/:id/all"],
        ["/six", "http://[::1]:81"],
        ["/own/:id", "/items/:id"],
    ]);
    let to = |target| found(&routing, target, &[]);
    assert_eq!(to("/docs/a/b?x=1"), "https docs.example.com 443 /v1/a/b?from=a/b&x=1");
    assert_eq!(to("/docs"), "https docs.example.com 443 /v1/?from=");
    assert_eq!(to("/api/7"), "http 10.0.0.1 8080 /items/7/all");
    assert_eq!(to("/six?x"), "http [::1] 81 /?x");
    assert_eq!([to("/own/1"), to("/other")], ["/items/1", "/other"]);
    assert!(routing.has_elsewhere() && !elsewhere(&[["/a", "/b"]]).has_elsewhere());
    assert!(routing.is_elsewhere(&Request::new("POST", "/api/7"), None));
    assert!(!routing.is_elsewhere(&Request::new("POST", "/own/7"), None));
    // It comes before the target takes the form that the rules see.
    assert!(routing.is_elsewhere(&Request::new("POST", "/own/../api/7"), None));
    assert!(routing.is_elsewhere(&Request::new("POST", "http://a.test/api/7"), None));
    assert!(!routing.is_elsewhere(&Request::new("POST", "/docs/../own/7"), None));
    assert_eq!(routing.denied.len(), 2);
    let of_host = Routing::of(|key| {
        (key == "routing.rules").then_some("rewrite\u{1f}/a\u{1f}http://b.test/\u{1f}host\u{1d}a.test")
    });
    assert!(of_host.is_elsewhere(&Request::new("POST", "/a"), Some("a.test")));
    assert!(!of_host.is_elsewhere(&Request::new("POST", "/a").header("Host", "a.test"), Some("c.test")));
}

#[test]
fn a_parameter_is_in_the_form_of_a_url() {
    let routing = elsewhere(&[["/a/:one", "http://b.test/x/:one?q=:one"], ["/b/:all*", "http://b.test/:all*"]]);
    for (given, sent) in [
        ("a@b:c", "a%40b%3Ac"),
        ("a&b=c", "a%26b%3Dc"),
        ("a#b", "a%23b"),
        ("a%2Fb", "a%2Fb"),
        ("a%zz%4", "a%25zz%254"),
        ("ñ", "%C3%B1"),
        ("...", "..."),
        ("a..b", "a..b"),
    ] {
        assert_eq!(found(&routing, &format!("/a/{given}"), &[]), format!("http b.test 80 /x/{sent}?q={sent}"));
    }
    // The query of the request goes on as it is, but it begins no fragment and ends no line.
    assert_eq!(found(&routing, "/b/a?x=1&y=/@:%20#z\r\n", &[]), "http b.test 80 /a?x=1&y=/@:%20%23z%0D%0A");
}

#[test]
fn no_parameter_changes_the_host_nor_the_path_before_it() {
    let routing = elsewhere(&[["/a/:all*", "http://b.test/in/:all*"], ["/root/:all*", "http://b.test/:all*"]]);
    for value in [
        "..",
        ".",
        "../x",
        "x/../../y",
        "x/..",
        "%2e%2e/x",
        ".%2E/x",
        "%2e",
        "x%2f..%2fy",
        "..%5cx",
        "x\\..\\y",
        "..;/x",
        "..;a=b/x",
        "%2e%2e%3b/x",
    ] {
        assert_eq!(found(&routing, &format!("/a/{value}"), &[]), "400 ", "{value}");
    }
    for (value, path) in [
        ("@evil.test", "/%40evil.test"),
        (":81@evil.test/x", "/%3A81%40evil.test/x"),
        ("/evil.test/x", "/evil.test/x"),
        ("\\evil.test", "/%5Cevil.test"),
        ("http://evil.test", "/http%3A//evil.test"),
        ("%0d%0aHost:%20evil.test", "/%0d%0aHost%3A%20evil.test"),
        ("?x", "/?x"),
    ] {
        assert_eq!(found(&routing, &format!("/root/{value}"), &[]), format!("http b.test 80 {path}"), "{value}");
    }
}
