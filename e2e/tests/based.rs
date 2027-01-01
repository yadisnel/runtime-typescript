//! A program under a base path: where its redirects lead, and the path that its components see.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const UNDER_SHOP: &str = "\n[routing]\nbase_path = \"/shop\"\n";

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(&folder("toolchain")));

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("based").join(name)
}

fn start(name: &str) -> Server {
    Server::start(&TOOLCHAIN.program_set(name, &folder("programs"), UNDER_SHOP), &[("RT_CORES", "1")])
}

#[test]
fn a_redirect_leads_to_a_page_of_the_program() {
    let server = start("pages");
    let mut client = Client::connect(server.address);
    let moved = client.get("/shop/books/2");
    assert_eq!((moved.status, moved.header("location")), (302, Some("http://localhost/shop/books/1")));
    assert_eq!(client.get("/shop/books/1").status, 200);
}

#[test]
fn a_component_sees_the_path_that_the_routes_have() {
    let server = start("navigation");
    let page = Client::connect(server.address).get("/shop/teams/red").body;
    assert!(page.contains("<output><!--[-->/teams/red<!--]-->"), "{page}");
}
