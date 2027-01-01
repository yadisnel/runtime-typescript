//! `examples/rest-api` built with `rt build` and asked from outside: the routes, their parameters, the queries, the bodies
//! the middleware and what the database keeps.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const EARTHSEA: &str = r#"{"id":1,"title":"A Wizard of Earthsea","author":"ursula-k-le-guin","year":1968}"#;
/// The database that `compose.yaml` makes for the example.
const DATABASE: &str = "postgres://postgres:test@postgres:5432/books";
const KINDRED: &str = r#"{"id":2,"title":"Kindred","author":"octavia-e-butler","year":1979}"#;

fn send(client: &mut Client, head: &str, body: &str) -> Answer {
    let length = body.len();
    client.send(format!("{head}\r\nhost: localhost\r\ncontent-length: {length}\r\n\r\n{body}").as_bytes());
    client.answer()
}

fn paths(client: &mut Client) {
    for (path, status, expected) in [
        ("/books/1", 200, EARTHSEA),
        ("/books/9", 404, "There is no book 9"),
        ("/books/one", 404, ""),
        ("/books/01", 404, ""),
        ("/none", 404, ""),
        ("/books/", 200, EARTHSEA),
    ] {
        let answer = client.get(path);
        assert_eq!(answer.status, status, "{path}");
        assert!(answer.body.contains(expected), "{path}: {}", answer.body);
        assert_eq!(answer.header("x-api-version"), Some("1"), "{path}");
    }
    assert_eq!(client.get("/books/%zz").status, 400);
}

fn methods(client: &mut Client) {
    let allow = "GET, HEAD, PUT, DELETE, OPTIONS";
    let refused = send(client, "POST /books/1 HTTP/1.1", "");
    assert_eq!((refused.status, refused.header("allow")), (405, Some(allow)));
    let asked = send(client, "OPTIONS /books/1 HTTP/1.1", "");
    assert_eq!((asked.status, asked.header("allow")), (204, Some(allow)));
}

fn queries(client: &mut Client) {
    assert_eq!(client.get("/books?from=1975").body, format!("[{KINDRED}]"));
    assert_eq!(client.get("/books?from=1975&author=ursula-k-le-guin").body, "[]");
    let wrong = client.get("/books?from=long-ago");
    assert_eq!((wrong.status, wrong.header("content-type")), (400, Some("application/problem+json")));
    assert!(wrong.body.contains(r#""pointer":"/from""#), "{}", wrong.body);
}

fn bodies(client: &mut Client) {
    let head = "PUT /books/4 HTTP/1.1\r\ncontent-type: application/json";
    let draft = r#"{"title":"Babel-17","author":"samuel-r-delany","year":1966}"#;
    let right = send(client, head, draft);
    let expected = r#"{"id":4,"title":"Babel-17","author":"samuel-r-delany","year":1966}"#;
    assert_eq!((right.status, right.body.as_str()), (201, expected));
    assert_eq!(send(client, head, draft).status, 200, "the number has its book already");
    assert_eq!(client.get("/books/4").body, expected);
    assert_eq!(send(client, "DELETE /books/4 HTTP/1.1", "").status, 204);
    assert_eq!(client.get("/books/4").status, 404);
    let wrong = send(client, head, r#"{"title":3,"author":"x","year":1.5}"#);
    assert_eq!(wrong.status, 400);
    assert!([r#""pointer":"/title""#, r#""pointer":"/year""#].iter().all(|part| wrong.body.contains(part)));
    assert_eq!(send(client, "PUT /books/4 HTTP/1.1\r\ncontent-type: text/plain", "x").status, 415);
}

fn middleware(client: &mut Client) {
    let path = "GET /authors/octavia-e-butler/books HTTP/1.1";
    let unknown = send(client, path, "");
    assert_eq!((unknown.status, unknown.header("x-api-version")), (401, Some("1")));
    let known = send(client, &format!("{path}\r\nx-reader: Ana"), "");
    assert_eq!(known.body, format!(r#"{{"reader":"Ana","books":[{KINDRED}]}}"#));
}

#[test]
fn the_example_answers_by_its_route_files() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).example("rest-api", &folder.join("rest-api"));
    // The migrations are in the folder where the program runs.
    let mut command = Command::new(&program);
    command.current_dir(folder.join("rest-api/rest-api"));
    let server = Server::run(&mut command, &[("RT_CORES", "2"), ("DATABASE_URL", DATABASE)]);
    let mut client = Client::connect(server.address);
    paths(&mut client);
    methods(&mut client);
    queries(&mut client);
    bodies(&mut client);
    middleware(&mut client);
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}
