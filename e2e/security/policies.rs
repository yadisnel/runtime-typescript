//! The policy that the pages have when nobody writes one: with the nonce of the request, or with the hashes of what the
//! build has put in the page. Both browsers load them and refuse nothing. `policies.html` opens each page.

#![cfg(target_os = "linux")]

use std::net::SocketAddr;
use std::path::Path;
use std::sync::LazyLock;

use rt_e2e::browser::{Browser, Engine};
use rt_e2e::client::Client;
use rt_e2e::front::{Front, Own, REPORTS};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const REFUSED: &str = "<!DOCTYPE html><title>Refused</title><script>document.documentElement.dataset.read = 1</script>";

/// Who puts a script in each page, in a report of Firefox: an extension that comes with it. The page has not asked for it.
const EXTENSION: &str = "\"source-file\":\"moz-extension";

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// A program of `e2e/programs` that runs.
fn server(name: &str) -> Server {
    let program = TOOLCHAIN.program(name, &Path::new(env!("CARGO_TARGET_TMPDIR")).join("policies"));
    Server::start(&program, &[("RT_CORES", "1")])
}

/// Opens in each browser the `pages`, a list of JSON with the path of each one, a text that its scripts leave in it and
/// whether they mark it. `expected` is how many styles of each one work.
fn look(server: SocketAddr, name: &str, pages: &str, expected: &[&str]) {
    let html = "text/html; charset=utf-8";
    let own = |path, kind, policy, body: &str| Own { path, kind, policy, body: body.as_bytes().to_vec() };
    let files = [
        own("/own/walk.js", "text/javascript", "", include_str!("../src/walk.js")),
        own("/own/policies", html, "", include_str!("policies.html")),
        own("/own/pages", "application/json", "", pages),
        own("/own/refused", html, "script-src 'self'", REFUSED),
    ];
    for engine in Engine::ALL {
        let front = Front::before(server, files.to_vec());
        let url = format!("http://localhost:{}/own/policies", front.address.port());
        let profile = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("policies/{name}-{engine:?}"));
        let _browser = Browser::with(engine, &url, &profile);
        let told = front.waited("lines", |_| true).concat();
        assert_eq!(told.lines().collect::<Vec<_>>(), expected, "{engine:?}: {:?}", front.told(REPORTS));
        // The page that has to be refused is the last one, so what the others had is there already.
        let is_control = |report: &str| report.contains("/own/refused") && !report.contains(EXTENSION);
        let mut reports = front.waited(REPORTS, is_control);
        reports.retain(|report| !report.contains(EXTENSION));
        assert_eq!(reports.len(), 1, "{engine:?}: {reports:?}");
    }
}

/// The nonce of the policy of a new request, which is the usual one, and of the styles of its page.
fn nonce(client: &mut Client) -> String {
    let page = client.get("/books/1");
    let policy = page.header("content-security-policy").unwrap_or_default();
    let nonce = policy.split("'nonce-").nth(1).and_then(|rest| rest.split('\'').next()).unwrap_or_default();
    assert_eq!(
        policy,
        format!(
            "default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'nonce-{nonce}'; \
             style-src-attr 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'self'; \
             frame-ancestors 'self'"
        )
    );
    // 16 bytes in base64url.
    assert_eq!(nonce.len(), 22, "{policy}");
    assert!(page.body.contains(&format!("<style nonce=\"{nonce}\">")), "{}", page.body);
    nonce.to_owned()
}

#[test]
fn a_page_has_the_nonce_of_its_request_and_nothing_of_it_is_refused() {
    let server = server("pages");
    let mut client = Client::connect(server.address);
    assert_ne!(nonce(&mut client), nonce(&mut client));
    let pages = r#"[["/books/1", "Kindred <1>", false], ["/slow", "late", false]]"#;
    look(server.address, "nonces", pages, &["/books/1 2 of 2", "/slow 1 of 1", "refused nothing", "end"]);
}

#[test]
fn a_page_of_the_build_has_the_hashes_of_what_is_in_it_and_nothing_of_it_is_refused() {
    let server = server("stills");
    let mut client = Client::connect(server.address);
    let made = client.get("/books/kindred");
    let policy = made.header("content-security-policy").unwrap_or_default();
    let scripts = policy.split("; ").find(|part| part.starts_with("script-src ")).unwrap_or_default();
    assert!(scripts.contains("'sha256-") && !policy.contains("'nonce-"), "{policy}");
    // The build does not make the last book, and the cart has a shell of the build and a part of the request.
    let pages = r#"[["/", "Books", false], ["/books/kindred", "kindred", true], ["/books/other", "other", true],
        ["/cart", "The cart of nobody", false]]"#;
    let expected =
        ["/ 1 of 1", "/books/kindred 0 of 0", "/books/other 0 of 0", "/cart 0 of 0", "refused nothing", "end"];
    look(server.address, "hashes", pages, &expected);
}
