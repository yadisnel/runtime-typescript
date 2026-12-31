//! The messages of an island in a browser: it speaks the language of its page, with a file that has only what it says.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::browser::{Browser, shown};
use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

#[test]
fn an_island_speaks_the_language_of_its_page() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("spoken");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("spoken", &place);
    let server = Server::start(&program, &[("RT_CORES", "1")]);

    let mut client = Client::connect(server.address);
    let page = client.get("/").body;
    let (_, after) = page.split_once("data-t=\"es ").expect("the language of the island and its file");
    let address = after.split('"').next().expect("an address");
    let texts = client.get(address).body;
    assert!(texts.contains("cosas"), "{texts}");
    assert!(!["things", "Your cart", "Tu cesta"].iter().any(|text| texts.contains(text)), "{texts}");

    let url = format!("http://localhost:{}/", server.address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    assert_eq!(shown(server.address, |seen| !seen.is_empty()), "1 cosa, 2 cosas");
}
