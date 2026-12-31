//! The address of the images of the runtime, which a project turns on with a route of its own.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

#[test]
fn the_images_of_the_runtime_answer_once_a_project_has_their_route() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("images", &folder.join("images"));
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    client.send(b"POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\n\r\n");
    assert_eq!(client.answer().body, "kept");

    client.send(b"GET /_rt/img?src=drawing&w=4 HTTP/1.1\r\nhost: localhost\r\naccept: image/webp\r\n\r\n");
    let (image, _) = client.answer_of_bytes();
    assert_eq!((image.status, image.header("content-type")), (200, Some("image/webp")));
    // Only what the route lists: its widths, and no image of another server.
    for query in ["src=drawing&w=5", "src=https%3A%2F%2Fexample.com%2Fa.png&w=4"] {
        assert_eq!(client.get(&format!("/_rt/img?{query}")).status, 400, "{query}");
    }
    // The signed addresses have no route here.
    assert_eq!(client.get("/_rt/storage/drawing").status, 404);
    assert_eq!(server.stop().code, Some(0));
}
