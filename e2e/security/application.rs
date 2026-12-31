//! The attacks against an application that `rt new` has just made with the template `fullstack`, without a change:
//! what it stops is what anybody has from the first day.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, done};
use rt_e2e::visitor::Visitor;

/// `limits.header_timeout` of a project that does not set it.
const HEADER_TIMEOUT: Duration = Duration::from_secs(5);
/// `limits.body` and `limits.headers`, the same.
const BODY: usize = 1 << 20;
const HEADERS: usize = 64 << 10;
const PASSWORD: &str = "correct horse battery";
const HERE: &str = "http://localhost";
/// What leaves a text, an attribute or a script when nothing escapes it.
const SCRIPT: &str = "\"'></script><script>alert(1)</script>";

/// The folder of the project, once it is built.
static PROJECT: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let place = folder.join("application");
    if place.exists() {
        fs::remove_dir_all(&place).expect("the folder of the last run");
    }
    fs::create_dir_all(&place).expect("a folder");
    let toolchain = Toolchain::install(folder);
    done(toolchain.rt().args(["new", "site", "--no-git", "--template", "fullstack"]).current_dir(&place));
    let project = place.join("site");
    done(toolchain.rt().arg("build").current_dir(&project));
    project
});

/// The server of the test `name`, with a database of its own.
fn server(name: &str) -> Server {
    let database = PROJECT.join(format!("{name}.db"));
    let variables = [
        ("RT_CORES", "2"),
        ("RT_SECRET", "a secret that only this test has"),
        ("DATABASE", database.to_str().expect("a path")),
        ("SMTP_HOST", "127.0.0.1"),
        ("SMTP_PORT", "1"),
    ];
    // The migrations are in the folder where the program runs.
    Server::run(Command::new(PROJECT.join("dist/site")).current_dir(&*PROJECT), &variables)
}

/// Somebody new with an account, who sees the page of the tasks.
fn signed_up(server: &Server, name: &str) -> Visitor {
    let mut visitor = Visitor::open(server.address, "en", "/sign-up");
    visitor.send(0, &[("name", name), ("email", &format!("{name}@example.com")), ("password", PASSWORD)]);
    assert_eq!((visitor.page.status, visitor.path.as_str()), (200, "/tasks"), "{:?}", visitor.page);
    visitor
}

/// The path of the page of the only task of `visitor`.
fn task(visitor: &Visitor) -> String {
    let link = visitor.page.body.split("href=\"").find(|rest| rest.starts_with("/tasks/")).expect("a task");
    link.split('"').next().expect("the end of the address").to_owned()
}

/// What the server answers to `bytes` in a connection of its own, and whether that goes on.
fn answered(server: &Server, bytes: &str) -> (Answer, bool) {
    let mut client = Client::connect(server.address);
    client.send(bytes.as_bytes());
    let answer = client.answer();
    let goes_on = !client.is_closed();
    (answer, goes_on)
}

#[test]
fn what_a_person_writes_runs_in_no_page() {
    let server = server("scripts");
    let mut ada = signed_up(&server, "ada");
    ada.send(0, &[("title", SCRIPT)]);
    let page = task(&ada);
    // The text of the list and the data of its island, and then the attribute of the field and the title of the page.
    for path in ["/tasks", &page] {
        ada.go(path);
        assert_eq!(ada.page.status, 200, "{path}");
        let body = &ada.page.body;
        assert!(body.contains("alert(1)") && !body.contains("<script>alert(1)"), "{path}: {body}");
        assert!(!body.contains("\"'>"), "{path}: {body}");
        let policy = ada.page.header("content-security-policy").unwrap_or_default();
        assert!(policy.contains("script-src 'self' 'nonce-") && policy.contains("object-src 'none'"), "{policy}");
        assert_eq!(ada.page.header("x-content-type-options"), Some("nosniff"), "{path}");
    }
}

#[test]
fn what_a_person_writes_is_no_part_of_a_query() {
    let server = server("queries");
    let mut ada = signed_up(&server, "ada");
    let title = "x'); drop table tasks; --";
    ada.send(0, &[("title", title)]);
    ada.go("/tasks");
    assert!(ada.page.body.contains("drop table tasks"), "{}", ada.page.body);
    ada.go("/tasks/%27%20or%20%271%27%3D%271");
    assert_eq!(ada.page.status, 404);
    let mut nobody = Visitor::open(server.address, "en", "/sign-in");
    nobody.send(0, &[("email", "ada@example.com"), ("password", "' or '1'='1")]);
    assert!(!nobody.page.body.contains("href=\"/tasks\""), "{}", nobody.page.body);
    nobody.go("/tasks");
    assert!(!nobody.page.body.contains("drop table"), "{}", nobody.page.body);
}

#[test]
fn a_person_neither_reads_nor_changes_what_another_one_has() {
    let server = server("owners");
    let mut ada = signed_up(&server, "ada");
    ada.send(0, &[("title", "Private notes")]);
    let page = task(&ada);
    ada.go(&page);
    let changes = ada.fill(0, &[("title", "Taken")]);
    let mut eve = signed_up(&server, "eve");
    // Her own token and the action and the task of the other one.
    let mut own = eve.fill(0, &[]);
    own.action.clone_from(&changes.action);
    let given = changes.fields.iter().filter(|(name, _)| name == "id" || name == "title").cloned();
    own.fields.extend(given);
    eve.ask_from(HERE, &own.action, Some(&own.body()));
    assert_eq!(eve.page.status, 404, "{:?}", eve.page);
    eve.go(&page);
    assert!(eve.page.status == 404 && !eve.page.body.contains("Private notes"), "{:?}", eve.page);
    ada.go("/tasks");
    assert!(ada.page.body.contains("Private notes") && !ada.page.body.contains("Taken"), "{}", ada.page.body);
}

#[test]
fn another_site_sends_no_form_of_a_person() {
    let server = server("forgeries");
    let mut ada = signed_up(&server, "ada");
    let form = ada.fill(0, &[("title", "Forged")]);
    let mut without = form.clone();
    without.fields.retain(|(name, _)| name == "title");
    assert!(without.fields.len() < form.fields.len(), "the form has a token: {form:?}");
    for (origin, form) in [("https://evil.example", &form), (HERE, &without)] {
        ada.ask_from(origin, &form.action, Some(&form.body()));
        assert_eq!(ada.page.status, 403, "{origin}: {:?}", ada.page);
    }
    ada.go("/tasks");
    assert!(!ada.page.body.contains("Forged"), "{}", ada.page.body);
    // The same form from its own page goes through.
    ada.send(0, &[("title", "Forged")]);
    assert!(ada.page.body.contains("Forged"), "{}", ada.page.body);
}

#[test]
fn a_script_cannot_read_a_session_and_another_site_shows_no_page() {
    let server = server("cookies");
    let mut ada = Visitor::open(server.address, "en", "/sign-up");
    let form = ada.fill(0, &[("name", "ada"), ("email", "ada@example.com"), ("password", PASSWORD)]);
    ada.ask_from(HERE, &form.action, Some(&form.body()));
    let cookies: Vec<&str> =
        ada.page.headers.iter().filter(|(name, _)| name == "set-cookie").map(|(_, value)| value.as_str()).collect();
    // The script of the page sends the token of its forms, so it reads that one.
    let (tokens, sessions): (Vec<&str>, _) = cookies.iter().partition(|cookie| cookie.contains("-csrf="));
    assert!(!sessions.is_empty(), "{:?}", ada.page);
    assert!(sessions.iter().all(|cookie: &&str| cookie.contains("; HttpOnly")), "{sessions:?}");
    for cookie in tokens.into_iter().chain(sessions) {
        assert!(cookie.contains("; Secure") && cookie.contains("; SameSite=Lax"), "{cookie}");
    }
    for path in ["/", "/sign-in", "/none"] {
        ada.go(path);
        assert_eq!(ada.page.header("x-frame-options"), Some("SAMEORIGIN"), "{path}");
        let policy = ada.page.header("content-security-policy").unwrap_or_default();
        assert!(policy.contains("frame-ancestors 'self'"), "{path}: {policy}");
    }
}

#[test]
fn an_address_leads_neither_out_of_the_site_nor_out_of_its_files() {
    let server = server("addresses");
    for path in [
        "//evil.example",
        "//evil.example/%2e%2e",
        "/%5Cevil.example",
        "/tasks?next=https://evil.example",
        "/sign-in?next=//evil.example",
        "/tasks/%0D%0Aset-cookie:%20a=b",
        "/..%2Frt.toml",
        "/../rt.toml",
        "/%2e%2e/rt.toml",
        "/assets/..%2F..%2Frt.toml",
        "/_rt/assets/../../rt.toml",
        "/..%5Crt.toml",
        "/rt.toml%00.png",
        "/addresses.db",
        "/migrations/",
    ] {
        let answer = Client::connect(server.address).get(path);
        let location = answer.header("location").unwrap_or_default();
        let is_inside = !location.starts_with("//") && (location.starts_with('/') || location.starts_with(HERE));
        assert!(location.is_empty() || is_inside, "{path}: {location}");
        assert!(!answer.body.contains("[package]") && !answer.body.contains("SQLite format"), "{path}: {answer:?}");
        assert!(!answer.headers.iter().any(|(_, value)| value.starts_with("a=b")), "{path}: {answer:?}");
    }
}

#[test]
fn a_message_with_two_readings_or_over_the_limits_is_refused() {
    let server = server("messages");
    let hidden = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    for fields in [
        "content-length: 4\r\ntransfer-encoding: chunked\r\n",
        "content-length: 4\r\ncontent-length: 5\r\n",
        "transfer-encoding: chunked, identity\r\n",
        "transfer-encoding : chunked\r\n",
    ] {
        let request = format!("POST /sign-in HTTP/1.1\r\nhost: localhost\r\n{fields}\r\n0\r\n\r\n{hidden}");
        let (answer, goes_on) = answered(&server, &request);
        assert_eq!((answer.status, goes_on), (400, false), "{fields:?}");
    }
    // An action of the application takes no more than the usual body.
    let action = Visitor::open(server.address, "en", "/sign-in").fill(0, &[]).action;
    let large = format!(
        "POST {action} HTTP/1.1\r\nhost: localhost\r\norigin: {HERE}\r\n\
         content-type: application/x-www-form-urlencoded\r\ncontent-length: {}\r\n\r\n",
        BODY + 1
    );
    let mut client = Client::connect(server.address);
    client.send(large.as_bytes());
    assert_eq!(client.answer().status, 413);
    let start = "GET / HTTP/1.1\r\nhost: localhost\r\nx: ";
    let (answer, goes_on) = answered(&server, &format!("{start}{}", "y".repeat(HEADERS + 1 - start.len())));
    assert_eq!((answer.status, goes_on), (431, false));
}

#[test]
fn a_client_that_sends_its_headers_slowly_loses_its_connection() {
    let server = server("slow");
    let mut slow = Client::connect(server.address);
    let begin = Instant::now();
    slow.send(b"GET / HTTP/1.1\r\nhost: localhost\r\n");
    assert_eq!(Client::connect(server.address).get("/").status, 200, "the others go on");
    assert!(slow.is_closed());
    let waited = begin.elapsed();
    assert!((HEADER_TIMEOUT / 2..HEADER_TIMEOUT * 2).contains(&waited), "{waited:?}");
}
