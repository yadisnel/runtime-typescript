//! What the service worker of a site does, build after build, against a network and the caches of an origin that are in
//! `worker_runner.mjs`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::{NoStubs, Settings, worker};
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text};

/// The lists of each build of the site.
const BUILDS: [(&str, &str); 4] = [
    (
        "pages",
        "{ version: \"1\", files: [\"/_a/a.1.css\"], offline: \"/offline\",\n\
         pages: [\"/\", \"/about\", \"/offline\", \"/account\", \"/basket\", \"/old\", \"/gone\"] }",
    ),
    ("assets", "{ version: \"2\", files: [\"/_a/a.1.css\", \"/_a/b.2.js\"], pages: [], offline: \"\" }"),
    ("broken", "{ version: \"3\", files: [\"/_a/gone.4.js\"], pages: [], offline: \"\" }"),
    ("nothing", "{ version: \"4\", files: [], pages: [], offline: \"\" }"),
];

const EXPECTED: &str = "\
pages.js
  asks for / omit manual 1, /_a/a.1.css, /about omit manual 1, /account omit manual 1, /basket omit manual 1, /gone omit manual 1, /offline omit manual 1, /old omit manual 1
  preloads
  of the program:\x20
  rt https://shop.example/ 1: / /_a/a.1.css /about /offline
  GET /about?from=home: /about of the network
  GET /news: asked for by the browser
  GET /_a/a.1.css: /_a/a.1.css of the cache
  GET /_a/other.3.png: of the browser
  POST /about: of the browser
  GET /about?from=home: /about of the cache
  GET /news: /offline of the cache
assets.js
  asks for /_a/b.2.js
  does not preload
  of the program:\x20
  rt https://shop.example/ 2: /_a/a.1.css /_a/b.2.js
  GET /about?from=home: of the browser
  GET /news: of the browser
  GET /_a/a.1.css: /_a/a.1.css of the cache
  GET /_a/other.3.png: of the browser
  POST /about: of the browser
  GET /about?from=home: of the browser
  GET /news: of the browser
broken.js
  The file /_a/gone.4.js answers with 404
  asks for /_a/gone.4.js
nothing.js
  does not wait
  asks for nothing
  goes away
  of the program:\x20
  GET /about?from=home: of the browser
  GET /news: of the browser
  GET /_a/a.1.css: of the browser
  GET /_a/other.3.png: of the browser
  POST /about: of the browser
  GET /about?from=home: of the browser
  GET /news: of the browser
";

#[test]
fn a_worker_keeps_what_the_build_lists_and_nothing_of_one_person() {
    let program = checked(&[("main.ts", "export const a = 1;\n")]).program;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for is_release in [false, true] {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("worker-{is_release}"));
        fs::create_dir_all(&folder).expect("a folder");
        let settings = Settings {
            is_release,
            is_hot: false,
            library: &library_text,
            messages: &HashMap::new(),
            stubs: &NoStubs,
            has_links: false,
            first: &[],
            served: &|name, _| name.to_owned(),
        };
        let code = worker(&program, &settings);
        let files = BUILDS.map(|(name, lists)| {
            let file = folder.join(format!("{name}.js"));
            fs::write(&file, format!("const rtSite = {lists};\n{code}")).expect("a worker");
            file
        });
        let runner = root.join("tests/client/worker_runner.mjs");
        let node = node_of_tests(&root.join("../..")).expect("Node");
        let ran = Command::new(node).arg(runner).args(files).output().expect("the engine");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), "");
        assert_eq!(String::from_utf8_lossy(&ran.stdout), EXPECTED, "{code}");
    }
}
