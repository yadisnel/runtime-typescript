//! The redirects, the rewrites and the form of the paths.

use rt_http_proto::http1::Request;
use rt_std_http::routing::Routing;

const RULES: &str = "permanent\u{1f}/blog/:slug\u{1f}/posts/:slug\u{1f}host\u{1d}old.example.com\u{1e}\
                     temporary\u{1f}/docs/:path*\u{1f}https://docs.example.com/:path*?from=:path*#top\u{1e}\
                     temporary\u{1f}/go/:path*\u{1f}/:path*\u{1e}\
                     temporary\u{1f}/shop\u{1f}/new-shop\u{1f}cookie\u{1d}beta\u{1d}1\u{1f}query\u{1d}v\u{1e}\
                     temporary\u{1f}/page\u{1f}/mobile\u{1f}header\u{1d}X-Device\u{1d}phone\u{1f}header\u{1d}Accept\u{1e}\
                     rewrite\u{1f}/api/:version/users\u{1f}/users?api=:version\u{1e}\
                     wrong\u{1f}/a\u{1f}/b";

fn routing(base_path: &str, trailing_slash: &str) -> Routing {
    let (base_path, trailing_slash) = (base_path.to_owned(), trailing_slash.to_owned());
    Routing::of(|key| match key {
        "routing.base_path" => Some(&*base_path),
        "routing.trailing_slash" => Some(&*trailing_slash),
        _ => Some(RULES),
    })
}

/// What a request finds: `status location`, or the target that the program gets.
fn found(routing: &Routing, target: &str, headers: &[(&str, &str)]) -> String {
    let mut request =
        headers.iter().fold(Request::new("GET", target), |request, (name, value)| request.header(name, value));
    match routing.apply(&mut request) {
        Some(answer) => {
            let location = answer.headers.iter().find(|(name, _)| name == "Location");
            format!("{} {}", answer.status, location.map_or("", |(_, value)| value))
        }
        None => request.target,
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
