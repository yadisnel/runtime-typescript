//! The forms of `examples/fullstack` looked at with the axe-core that `scripts/fetch-pinned.sh` pins, in both browsers and
//! in light and dark colours: empty, with a session and with what was wrong. `accessible.html` is what the person does.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

use rt_e2e::browser::{Browser, Engine};
use rt_e2e::front::{Front, Own};
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, done, root};

/// What the walk tells.
const SEEN: [&str; 14] = [
    "sign up: wrong nothing, refused false, light right, dark right",
    "sign up with errors: wrong name password, refused false, light right, dark right",
    "no tasks: wrong nothing, refused false, light right, dark right",
    "a task with errors: wrong title, refused false, light right, dark right",
    "a task: wrong nothing, refused false, light right, dark right",
    "change a task: wrong nothing, refused false, light right, dark right",
    "change a task with errors: wrong title, refused false, light right, dark right",
    "chat: wrong nothing, refused false, light right, dark right",
    "chat with errors: wrong body, refused false, light right, dark right",
    "a message: wrong nothing, refused false, light right, dark right",
    "sign up again: wrong nothing, refused true, light right, dark right",
    "sign in: wrong nothing, refused false, light right, dark right",
    "sign in with another password: wrong nothing, refused true, light right, dark right",
    "end",
];

/// The code of axe-core, unpacked in `folder`.
fn axe(folder: &Path) -> Vec<u8> {
    let mut fetch = Command::new(root().join("scripts/fetch-pinned.sh"));
    let archive = String::from_utf8(done(fetch.arg("axe-core").arg(folder)).stdout).expect("a path");
    done(Command::new("tar").arg("-xzf").arg(archive.trim()).arg("-C").arg(folder));
    fs::read(folder.join("package/axe.min.js")).expect("the code of axe-core")
}

fn files(axe: Vec<u8>) -> Vec<Own> {
    let (script, page) = ("text/javascript", "text/html; charset=utf-8");
    let [walk, forms] = [include_str!("../src/walk.js"), include_str!("accessible.html")].map(Vec::from);
    vec![
        Own { path: "/own/axe.js", kind: script, policy: "", body: axe },
        Own { path: "/own/walk.js", kind: script, policy: "", body: walk },
        Own { path: "/own/forms", kind: page, policy: "", body: forms },
    ]
}

#[test]
fn axe_finds_nothing_wrong_in_the_forms_of_the_application() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let place = folder.join("accessible");
    let _ = fs::remove_dir_all(&place);
    let program = Toolchain::install(folder).example("fullstack", &place);
    let files = files(axe(&place.join("axe-core")));
    for engine in Engine::ALL {
        // Each browser finds an application that nobody has used.
        let database = place.join(format!("{engine:?}.db"));
        let variables = [
            ("RT_SECRET", "a secret that only this test has"),
            ("DATABASE", database.to_str().expect("a path")),
            ("SMTP_HOST", "127.0.0.1"),
            ("SMTP_PORT", "1"),
        ];
        // The migrations are in the folder where the program runs.
        let server = Server::run(Command::new(&program).current_dir(place.join("fullstack")), &variables);
        let front = Front::before(server.address, files.clone());
        let url = format!("http://localhost:{}/own/forms", front.address.port());
        let _browser = Browser::with(engine, &url, &place.join(format!("{engine:?}")));
        let told = front.waited("lines", |_| true).concat();
        assert_eq!(told.lines().collect::<Vec<_>>(), SEEN, "{engine:?}");
    }
}
