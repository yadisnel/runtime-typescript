//! The server functions of a program, called from outside as a page calls them (044 FR-002, FR-004, FR-005, FR-006, FR-010).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// More than the three attempts of the task.
const WAIT: Duration = Duration::from_millis(300);

/// Posts `body` to `path` with some more headers.
fn post(client: &mut Client, path: &str, headers: &str, body: &str) -> Answer {
    let length = body.len();
    let head = format!("POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}\r\n{headers}\r\n");
    client.send(format!("{head}{body}").as_bytes());
    client.answer()
}

// covers 044/FR-002, 044/FR-004, 044/FR-005, 044/FR-006, 044/FR-010
#[test]
fn a_page_calls_the_functions_of_its_program() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("functions", &folder.join("functions"));
    // One core, so that every request finds the likes of the others.
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);

    let home = client.get("/");
    let lines: Vec<&str> = home.body.split('\n').collect();
    let [count, like, token, told] = lines[..] else { panic!("{home:?}") };
    assert_eq!(told, "");
    let list = client.get("/_rt/fn");
    let name = |url: &str| url.rsplit('/').next().expect("a name").to_owned();
    assert!(list.body.contains(&name(count)) && list.body.contains(&name(like)), "{list:?}");
    assert_eq!(list.header("x-around"), Some("/_rt/fn"));

    let first = client.get(&format!("{count}?i=1"));
    assert_eq!((first.status, first.body.as_str()), (200, "0"));
    let json = "content-type: application/json\r\naccept: application/json\r\norigin: http://localhost\r\n";
    let own = format!("{json}cookie: __Host-rt-csrf={token}\r\nx-rt-csrf: {token}\r\n");
    let refused = post(&mut client, like, json, "{\"post\":1,\"by\":\"ana\"}");
    assert_eq!(refused.status, 403);
    assert!(refused.body.contains("ERR_CSRF"), "{refused:?}");
    let wrong = post(&mut client, like, &own, "{\"post\":\"1\"}");
    assert_eq!(wrong.status, 400);
    assert!(wrong.body.contains("\"post\":[") && wrong.body.contains("\"by\":["), "{wrong:?}");
    let known = post(&mut client, like, &own, "{\"post\":1,\"by\":\"nobody\"}");
    assert_eq!(known.status, 409);
    assert!(known.body.contains("ERR_NOBODY"), "{known:?}");
    let done = post(&mut client, like, &own, "{\"post\":1,\"by\":\"ana\"}");
    assert_eq!((done.status, done.body.as_str()), (200, "1"));
    assert_eq!(done.header("x-rt-invalidate"), Some(&*name(count)));

    let form = format!(
        "content-type: application/x-www-form-urlencoded\r\naccept: text/html\r\norigin: http://localhost\r\n\
         referer: http://localhost/posts?page=2\r\ncookie: __Host-rt-csrf={token}\r\n"
    );
    let sent = post(&mut client, like, &form, &format!("post=1&by=eva&rt-csrf={token}"));
    assert_eq!((sent.status, sent.header("location")), (303, Some("http://localhost/posts?page=2")));
    assert_eq!(client.get(&format!("{count}?i=1")).body, "2");
    let gone = client.get("/_rt/fn/aaaaaaaaaaaaa");
    assert_eq!((gone.status, gone.header("x-rt-reload")), (409, Some("1")));

    sleep(WAIT);
    assert!(client.get("/").body.ends_with("\neva ana") || client.get("/").body.ends_with("\nana eva"));
    assert_eq!(server.stop().code, Some(0));
}
