//! What a page of the build says of itself.

use rt_std_assets::pages::{Info, signed};

const MARK: &str = "m4rk";
/// The SHA-256 of `a()` in base64, as `openssl dgst -sha256 -binary` gives it.
const OF_CALL: &str = "'sha256-qVpDBgj7bpq5hMAcGp3AOc79J3Y1Z4HvySTwKrWDoy4='";

fn sources(html: &str) -> (Vec<String>, Vec<String>, String) {
    let (Info { scripts, styles, .. }, html) = signed(html, MARK, Vec::new());
    (scripts, styles, html)
}

#[test]
fn the_scripts_of_the_renderer_go_by_their_hash() {
    let (scripts, styles, html) =
        sources("<p>a</p><script nonce=\"m4rk\">a()</script><script nonce=\"m4rk\">a()</script>");
    assert_eq!(scripts, [OF_CALL]);
    assert!(styles.is_empty());
    assert_eq!(html, "<p>a</p><script>a()</script><script>a()</script>");
}

#[test]
fn a_script_that_is_not_of_the_renderer_does_not_go() {
    let given = "<script>evil()</script><script nonce=\"other\">evil()</script>";
    assert_eq!(sources(given), (Vec::new(), Vec::new(), given.to_owned()));
}

#[test]
fn styles_have_their_own_sources() {
    let (scripts, styles, html) = sources("<style nonce=\"m4rk\">a()</style>");
    assert!(scripts.is_empty());
    assert_eq!(styles, [OF_CALL]);
    assert_eq!(html, "<style>a()</style>");
}

#[test]
fn a_script_of_another_site_goes_by_its_address() {
    let given = "<script src=\"https://a.example/x,y;z.js?v=1&amp;w\" data-a=\"1>0\" nonce=\"m4rk\" async></script>\
                 <script nonce=\"m4rk\" src=\"/own.js\"></script><link nonce=\"m4rk\" rel=\"preload\">";
    let (scripts, _, html) = sources(given);
    assert_eq!(scripts, ["https://a.example/x%2Cy%3Bz.js", "'self'"]);
    assert_eq!(html, given.replace(" nonce=\"m4rk\"", ""));
}

#[test]
fn the_tag_is_of_the_content() {
    let tag = |html: &str| signed(html, MARK, Vec::new()).0.tag;
    assert_eq!(tag("a"), tag("a"));
    assert_ne!(tag("a"), tag("b"));
    assert_eq!(tag("a").len(), 16);
}

#[test]
fn what_a_page_says_goes_in_one_text() {
    let pairs = [("content-type", "text/html"), ("x-empty", "")];
    let headers = pairs.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
    let all = signed("<script nonce=\"m4rk\">a()</script>", MARK, headers).0;
    for info in [all, Info { tag: "t".to_owned(), ..Info::default() }] {
        assert_eq!(Info::read(&info.written()), info);
    }
    assert_eq!(Info::read(""), Info::default());
}
