//! The pictures of the home page of `examples/fullstack` have their place before they come, in both browsers.
//! `pictures.html` holds them back and compares the page before and after.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

use rt_e2e::browser::{Browser, Engine};
use rt_e2e::front::{Front, Own};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

#[test]
fn the_pictures_of_the_home_page_move_nothing_when_they_come() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let place = folder.join("pictures");
    // A run before this one left its database there.
    let _ = fs::remove_dir_all(&place);
    let program = Toolchain::install(folder).example("fullstack", &place);
    let database = place.join("pictures.db");
    let variables = [
        ("RT_SECRET", "a secret that only this test has"),
        ("DATABASE", database.to_str().expect("a path")),
        ("SMTP_HOST", "127.0.0.1"),
        ("SMTP_PORT", "1"),
    ];
    // The migrations are in the folder where the program runs.
    let server = Server::run(Command::new(&program).current_dir(place.join("fullstack")), &variables);
    let own = |path, kind, body: &str| Own { path, kind, policy: "", body: body.as_bytes().to_vec() };
    let files = vec![
        own("/own/walk.js", "text/javascript", include_str!("../src/walk.js")),
        own("/own/pictures", "text/html; charset=utf-8", include_str!("pictures.html")),
    ];
    // Firefox does not say what moves.
    for (engine, shifts) in [(Engine::Chromium, "shifts: 0"), (Engine::Firefox, "shifts: not told")] {
        let front = Front::before(server.address, files.clone());
        let url = format!("http://localhost:{}/own/pictures", front.address.port());
        let _browser = Browser::with(engine, &url, &place.join(format!("{engine:?}")));
        let told = front.waited("lines", |_| true).concat();
        let seen = [shifts, "moved by its pictures: false", "moved by pictures without sizes: true", "end"];
        assert_eq!(told.lines().collect::<Vec<_>>(), seen, "{engine:?}");
    }
}
