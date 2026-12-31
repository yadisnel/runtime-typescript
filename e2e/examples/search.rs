//! `examples/fullstack` as a search engine sees it: every page of its sitemap has 100 in the SEO audits of Lighthouse,
//! and the sitemap is valid against the schema of sitemaps.org. `scripts/search` looks at both with the Chromium of the
//! image.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The pages that anybody reads.
const PAGES: [&str; 3] = ["/", "/sign-in", "/sign-up"];

/// Runs the check with `argument` and gives what it writes, once it finds nothing wrong.
fn check(argument: &str) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/search/run.sh");
    let output = Command::new("bash").arg(script).arg(argument).output().expect("the check runs");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let (out, errors) = (text(&output.stdout), text(&output.stderr));
    assert!(output.status.success(), "{out}\n{errors}");
    out
}

#[test]
fn a_search_engine_finds_nothing_wrong_in_the_application() {
    // The check has to find what is wrong in a site before it says that this one is right.
    check("--test");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let copy = folder.join("search");
    // A run before this one left its database there.
    let _ = fs::remove_dir_all(&copy);
    let program = Toolchain::install(folder).example("fullstack", &copy);
    let database = program.with_extension("db");
    let variables = [
        ("RT_SECRET", "a secret that only this test has"),
        ("DATABASE", database.to_str().expect("a path")),
        ("SMTP_HOST", "127.0.0.1"),
        ("SMTP_PORT", "1"),
    ];
    // The migrations are in the folder where the program runs.
    let mut command = Command::new(&program);
    let server = Server::run(command.current_dir(copy.join("fullstack")), &variables);
    let origin = format!("http://localhost:{}", server.address.port());
    let out = check(&origin);
    // Those that ask for a session are not for a search engine.
    assert!(out.contains(&format!("/sitemap.xml: {} pages\n", PAGES.len())), "{out}");
    for page in PAGES {
        assert!(out.contains(&format!("{origin}{page}: 100\n")), "{page} is not in\n{out}");
    }
}
