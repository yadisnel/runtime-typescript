//! The files that a program imports, in its executable and next to it, asked from outside (045 FR-007, FR-008, FR-009).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, root};

fn asked(client: &mut Client, line: &str, headers: &str) -> Answer {
    client.send(format!("{line} HTTP/1.1\r\nhost: localhost\r\n{headers}\r\n").as_bytes());
    client.answer()
}

/// The names in the folder of the assets that end in `end`.
fn names(folder: &Path, end: &str) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the folder of the assets");
    let names = entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned());
    names.filter(|name| name.ends_with(end)).collect()
}

// covers 045/FR-007, 045/FR-008, 045/FR-009
#[test]
fn the_server_answers_the_files_that_the_program_imports() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("assets", &folder.join("assets"));
    let beside = program.with_file_name("assets.assets");
    let [terms] = names(&beside, ".txt").try_into().expect("only the large file is next to the executable");
    assert_eq!(names(&beside, ".css"), [""; 0], "the sheet is in the executable");

    let server = Server::start(&program, &[("RT_CORES", "2")]);
    let mut client = Client::connect(server.address);
    let page = client.get("/shop/").body;
    let address = page.split(' ').next().expect("an address").to_owned();
    assert_eq!(address, format!("/shop/_a/{terms}"));

    // The file goes whole after its fields, and the connection goes on.
    let whole = asked(&mut client, &format!("GET {address}"), "");
    let source = fs::read_to_string(root().join("e2e/programs/assets/src/terms.txt")).expect("the file");
    assert_eq!(whole.status, 200);
    assert!(whole.body == source, "{} bytes of {}", whole.body.len(), source.len());
    assert_eq!(whole.header("content-type"), Some("text/plain; charset=utf-8"));
    assert_eq!(whole.header("cache-control"), Some("public, max-age=31536000, immutable"));
    let tag = whole.header("etag").expect("a tag").to_owned();
    let known = asked(&mut client, &format!("GET {address}"), &format!("if-none-match: {tag}\r\n"));
    assert_eq!((known.status, known.body.as_str()), (304, ""));

    assert_eq!(asked(&mut client, &format!("POST {address}"), "content-length: 0\r\n").status, 405);
    let missing = client.get("/shop/_a/none.txt");
    assert!(missing.status == 404 && missing.body != "the program", "{}", missing.body);
    assert_eq!(client.get("/shop/other").body, "the program");
    assert_eq!(server.stop().code, Some(0));
}
