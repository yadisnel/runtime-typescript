//! What the client router asks the server for, and what it puts in the page. `router.mjs` has the page, its server and its
//! clock.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::{NoStubs, Settings, write};
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text};

const PAGE: &str = include_str!("router.mjs");
const DOM: &str = include_str!("page.mjs");

/// What the page prints after `steps` in both builds, which is the same.
fn printed(name: &str, steps: &[&str]) -> Vec<String> {
    let program = checked(&[("main.ts", "export const a = 1;\n")]).program;
    let run = |is_release: bool| {
        let settings = Settings {
            is_release,
            is_hot: false,
            library: &library_text,
            messages: &HashMap::new(),
            stubs: &NoStubs,
            has_links: true,
            first: &[],
            served: &|name, _| format!("{name}.js"),
        };
        let made = write(&program, &[], &settings);
        assert_eq!(made.problems, []);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-router-{name}-{is_release}"));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        fs::write(folder.join("router.mjs"), PAGE).expect("the page");
        fs::write(folder.join("page.mjs"), DOM).expect("its elements");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
        let ran = Command::new(node).arg(folder.join("router.mjs")).args(steps).output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let development = run(false);
    assert_eq!(run(true), development);
    development
}

/// What comes late takes its place, and the templates of the program whose names begin as that place keep them.
#[test]
fn a_template_of_the_program_keeps_its_id() {
    let whole = "<template id=\"summary\">short</template><template id=\"s1-note\">note</template><p>came</p>";
    assert_eq!(printed("places", &["click /late"]), ["asks for /late", whole]);
}

#[test]
fn a_page_asked_for_ahead_is_used_once_before_30_seconds() {
    let steps = ["hover /a", "pass 29999", "hover /a", "click /a", "click /b", "click /a"];
    let expected =
        ["asks for /a", "/a of request 1", "asks for /b", "/b of request 2", "asks for /a", "/a of request 3"];
    assert_eq!(printed("used", &steps), expected);
}

#[test]
fn a_page_asked_for_ahead_is_asked_for_again_after_30_seconds() {
    let steps = ["hover /a", "pass 30000", "click /a"];
    assert_eq!(printed("old", &steps), ["asks for /a", "asks for /a", "/a of request 2"]);
    // The pointer asks for the new one, before that of another link, and the click uses it.
    let steps = ["hover /a", "pass 30000", "hover /a", "hover /b", "click /a"];
    assert_eq!(printed("again", &steps), ["asks for /a", "asks for /a", "asks for /b", "/a of request 2"]);
}

#[test]
fn a_page_asked_for_before_the_machine_slept_is_not_used() {
    let steps = ["hover /a", "sleep 30000", "click /a"];
    assert_eq!(printed("slept", &steps), ["asks for /a", "asks for /a", "/a of request 2"]);
}

#[test]
fn a_link_that_the_server_sends_to_another_page_keeps_its_place_and_its_query() {
    let expected = ["asks for /old", "asks for /new", "/new of request 2", "at https://site.example/new?q=a%20b#part"];
    assert_eq!(printed("moved", &["click /old?q=a%20b#part"]), expected);
}
