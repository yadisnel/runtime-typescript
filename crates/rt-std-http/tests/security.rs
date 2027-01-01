//! The headers that the server adds to protect who reads an answer.

use rt_http_proto::server::Response;
use rt_std_http::security::{Allowed, Security};

const POLICY: &str = "content-security-policy";

fn set(settings: &'static [(&'static str, &'static str)]) -> Security {
    Security::of(|key| settings.iter().find(|(own, _)| *own == key).map(|(_, value)| *value))
}

/// The headers of an answer with `own` once it is protected.
fn protected<'a>(
    security: &Security,
    own: &[(&str, &str)],
    is_tls: bool,
    allowed: impl Into<Allowed<'a>>,
) -> Vec<(String, String)> {
    let headers = own.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    let mut answer = Response { status: 200, headers, body: Vec::new() };
    security.protect(&mut answer, is_tls, allowed.into());
    answer.headers
}

fn value(headers: &[(String, String)], name: &str) -> Option<String> {
    headers.iter().find(|(own, _)| own == name).map(|(_, value)| value.clone())
}

#[test]
fn an_answer_has_the_usual_ones() {
    let headers = protected(&Security::default(), &[], true, None);
    let expected = [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("cross-origin-opener-policy", "same-origin"),
        ("x-frame-options", "SAMEORIGIN"),
        ("strict-transport-security", "max-age=31536000"),
        (
            POLICY,
            "default-src 'self'; script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self' \
             data:; object-src 'none'; base-uri 'self'; frame-ancestors 'self'",
        ),
    ];
    assert_eq!(headers, expected.map(|(name, value)| (name.to_owned(), value.to_owned())));
}

#[test]
fn the_assets_may_come_from_the_cdn() {
    let security = Security::of(|key| (key == "build.assets.cdn").then_some("https://cdn.example.com"));
    let policy = value(&protected(&security, &[], false, Some("Zm9v")), POLICY);
    let expected = "default-src 'self'; script-src 'self' https://cdn.example.com 'nonce-Zm9v'; style-src 'self' \
                    https://cdn.example.com 'nonce-Zm9v'; style-src-attr 'unsafe-inline'; img-src 'self' \
                    https://cdn.example.com data:; font-src 'self' https://cdn.example.com; media-src 'self' https://cdn.example.com; object-src 'none'; base-uri 'self'; \
                    frame-ancestors 'self'";
    assert_eq!(policy.as_deref(), Some(expected));
}

#[test]
fn a_page_of_the_build_goes_by_the_sources_of_its_scripts_and_styles() {
    let of = |name: &str| vec![format!("'sha256-{name}'"), "https://b.example/x.js".to_owned()];
    let (scripts, styles) = (of("a"), vec!["'sha256-c'".to_owned()]);
    let allowed = Allowed::Sources { nonce: None, scripts: &scripts, styles: &styles };
    let policy = value(&protected(&Security::default(), &[], false, allowed), POLICY).expect("a policy");
    assert!(
        policy.contains("; script-src 'self' 'sha256-a' https://b.example/x.js; style-src 'self' 'sha256-c'; "),
        "{policy}"
    );
    // The one of a shell has also what its request adds.
    let allowed = Allowed::Sources { nonce: Some("Zm9v"), scripts: &scripts, styles: &styles };
    let policy = value(&protected(&Security::default(), &[], false, allowed), POLICY).expect("a policy");
    assert!(policy.contains("; script-src 'self' 'nonce-Zm9v' 'sha256-a' https://b.example/x.js; "), "{policy}");
    let nothing = Allowed::Sources { nonce: None, scripts: &[], styles: &[] };
    let nothing = protected(&Security::default(), &[], false, nothing);
    assert_eq!(nothing, protected(&Security::default(), &[], false, None));
}

#[test]
fn a_policy_of_the_project_has_the_sources_where_a_browser_looks_for_them() {
    let (scripts, styles) = (["'sha256-a'".to_owned()], ["'sha256-c'".to_owned()]);
    let allowed = Allowed::Sources { nonce: None, scripts: &scripts, styles: &styles };
    let of = |policy| value(&protected(&set(policy), &[], false, allowed), POLICY);
    // Without `script-src` and `style-src`, `default-src` is that of both.
    let both = of(&[("security.csp", "img-src *; default-src 'self' 'nonce-{nonce}'")]);
    assert_eq!(both.as_deref(), Some("img-src *; default-src 'self' 'sha256-a' 'sha256-c'"));
    let upper = of(&[("security.csp", "Style-Src 'nonce-{nonce}'; SCRIPT-SRC 'nonce-{nonce}'")]);
    assert_eq!(upper.as_deref(), Some("Style-Src 'sha256-c'; SCRIPT-SRC 'sha256-a'"));
}

#[test]
fn a_time_of_nothing_turns_tls_only_off() {
    let none = set(&[("security.hsts", "0")]);
    let headers = protected(&none, &[], true, None);
    assert_eq!(value(&headers, "strict-transport-security").as_deref(), Some("max-age=0"), "a browser forgets it");
    assert_eq!(none.disabled(), ["security.hsts"]);
}

#[test]
fn the_one_of_tls_goes_only_through_tls() {
    let own = [("Strict-Transport-Security", "max-age=1")];
    assert_eq!(
        value(&protected(&Security::default(), &own, true, None), "Strict-Transport-Security").as_deref(),
        Some("max-age=1")
    );
    for own in [&own[..], &[]] {
        let headers = protected(&Security::default(), own, false, None);
        assert!(!headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("strict-transport-security")), "{headers:?}");
    }
}

#[test]
fn the_nonce_is_there_when_the_program_has_asked_for_it() {
    let policy = value(&protected(&Security::default(), &[], false, Some("Zm9v")), POLICY).expect("a policy");
    assert!(policy.contains("script-src 'self' 'nonce-Zm9v'; style-src 'self' 'nonce-Zm9v';"), "{policy}");
    let own = [(POLICY, "script-src 'nonce-{nonce}' 'strict-dynamic'")];
    let of = |nonce| value(&protected(&Security::default(), &own, false, nonce), POLICY);
    assert_eq!(of(Some("Zm9v")).as_deref(), Some("script-src 'nonce-Zm9v' 'strict-dynamic'"));
    assert_eq!(of(None).as_deref(), Some("script-src 'strict-dynamic'"), "nobody knows a nonce");
}

#[test]
fn what_the_program_writes_stays() {
    let own = [("Referrer-Policy", "no-referrer"), ("X-Frame-Options", "DENY"), ("cross-origin-opener-policy", "")];
    let headers = protected(&Security::default(), &own, false, None);
    assert_eq!(headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("referrer-policy")).count(), 1);
    assert_eq!(value(&headers, "cross-origin-opener-policy"), None, "without a value it is not wanted");
    assert!(value(&headers, POLICY).expect("a policy").ends_with("; frame-ancestors 'none'"));
}

#[test]
fn a_project_changes_them_one_by_one() {
    let security =
        set(&[("security.csp", "default-src 'none'"), ("security.frame", "deny"), ("security.hsts", "3600000000")]);
    let headers = protected(&security, &[], true, None);
    assert_eq!(value(&headers, POLICY).as_deref(), Some("default-src 'none'"));
    assert_eq!(value(&headers, "x-frame-options").as_deref(), Some("DENY"));
    assert_eq!(value(&headers, "strict-transport-security").as_deref(), Some("max-age=3600"));
    assert_eq!(security.disabled(), Vec::<&str>::new());
}

#[test]
fn a_project_turns_them_off() {
    let frame = set(&[("security.frame", "false")]);
    let headers = protected(&frame, &[], false, None);
    assert_eq!(value(&headers, "x-frame-options"), None);
    assert!(value(&headers, POLICY).expect("a policy").ends_with("base-uri 'self'"));
    assert_eq!(frame.disabled(), ["security.frame"]);
    let two = set(&[("security.csp", "false"), ("security.hsts", "false")]);
    let headers = protected(&two, &[], true, None);
    assert_eq!((value(&headers, POLICY), value(&headers, "strict-transport-security")), (None, None));
    assert_eq!(two.disabled(), ["security.csp", "security.hsts"]);
    let none = set(&[("security.headers", "false")]);
    let own = [(POLICY, "script-src 'nonce-{nonce}'")];
    assert_eq!(protected(&none, &own, true, Some("a")), [(POLICY.to_owned(), "script-src 'nonce-a'".to_owned())]);
    assert_eq!(none.disabled(), ["security.headers"]);
}

#[test]
fn a_project_says_which_origins_have_its_pages_in_a_frame() {
    const ORIGINS: (&str, &str) = ("security.frame", "https://partner.example,https://*.other.example:8443");
    const OWN: &str = "default-src 'none'";
    const EXPECTED: &str = "frame-ancestors 'self' https://partner.example https://*.other.example:8443";
    let policies = |security: &Security, own: &[(&str, &str)]| {
        let headers = protected(security, own, false, None);
        assert_eq!(value(&headers, "x-frame-options").filter(|frame| frame != "DENY"), None, "it cannot say them");
        headers.into_iter().filter(|(name, _)| name == POLICY).map(|(_, value)| value).collect::<Vec<_>>()
    };
    let usual = set(&[ORIGINS]);
    assert_eq!(usual.disabled(), Vec::<&str>::new());
    let given = policies(&usual, &[]);
    assert!(given.len() == 2 && given[0].ends_with("base-uri 'self'"), "{given:?}");
    assert_eq!(given[1], EXPECTED);
    assert_eq!(policies(&set(&[ORIGINS, ("security.csp", OWN)]), &[]), [OWN, EXPECTED]);
    assert_eq!(policies(&set(&[ORIGINS, ("security.csp", "false")]), &[]), [EXPECTED]);
    assert_eq!(policies(&usual, &[(POLICY, OWN)]), [OWN, EXPECTED]);
    let chosen = "frame-ancestors 'none'";
    assert_eq!(policies(&usual, &[(POLICY, chosen)]), [chosen], "what an answer says goes first");
    let denied = policies(&usual, &[("x-frame-options", "DENY")]);
    assert!(denied.len() == 1 && denied[0].ends_with("; frame-ancestors 'none'"), "{denied:?}");
    let free = policies(&usual, &[("x-frame-options", "")]);
    assert!(free.len() == 1 && !free[0].contains("ancestors"), "{free:?}");
}

#[test]
fn an_answer_of_another_server_has_no_usual_policy() {
    let of = |security: &Security, given: &[(&str, &str)]| {
        let headers = given.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        let mut answer = Response { status: 200, headers, body: Vec::new() };
        security.protect_elsewhere(&mut answer, true);
        answer.headers
    };
    let headers = of(&Security::default(), &[("Referrer-Policy", "no-referrer")]);
    assert_eq!(value(&headers, POLICY), None);
    assert_eq!(value(&headers, "x-content-type-options").as_deref(), Some("nosniff"));
    assert_eq!(value(&headers, "x-frame-options").as_deref(), Some("SAMEORIGIN"));
    assert_eq!(value(&headers, "cross-origin-opener-policy").as_deref(), Some("same-origin"));
    assert_eq!(value(&headers, "strict-transport-security").as_deref(), Some("max-age=31536000"));
    assert_eq!(headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("referrer-policy")).count(), 1);
    // The one of the project goes to the answers that have none.
    let own = set(&[("security.csp", "default-src 'none'")]);
    assert_eq!(value(&of(&own, &[]), POLICY).as_deref(), Some("default-src 'none'"));
    let given = "default-src https:";
    assert_eq!(value(&of(&own, &[(POLICY, given)]), POLICY).as_deref(), Some(given));
    assert_eq!(of(&set(&[("security.headers", "false")]), &[]), []);
}
