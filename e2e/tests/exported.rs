//! `rt build --static`: a site as files, which a host that runs no program can serve, and what it refuses.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};

use rt_e2e::toolchain::{Toolchain, copy_folder, root};

/// A route that needs the server, what `rt build --static` says of it, and its place.
const REFUSED: [(&str, &str, &str); 2] = [
    ("src/routes/now.ts", "export function GET(): Response {\n  return new Response(\"now\");\n}\n", "build::static"),
    (
        "src/routes/mine.tsx",
        "import type { Ctx } from \"rt:http\";\nimport type { JSX } from \"rt:ui\";\n\n\
         export default function Mine(props: { ctx: Ctx }): JSX.Element {\n  \
         return <h1>{props.ctx.cookies.get(\"name\") ?? \"\"}</h1>;\n}\n",
        "ctx.cookies",
    ),
];

fn project(name: &str) -> PathBuf {
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if project.exists() {
        fs::remove_dir_all(&project).expect("the folder of the last run");
    }
    copy_folder(&root().join("e2e/programs/exported"), &project);
    project
}

/// Runs `rt build --static` in `project`; whether it ends well, and what it says.
fn exported(toolchain: &Toolchain, project: &Path, options: &[&str]) -> (bool, String) {
    let output = toolchain.rt().args(["build", "--static"]).args(options).current_dir(project).output();
    let output = output.expect("the command");
    let said = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(said).expect("a text"))
}

fn read(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The files of the assets in `text`. An island has its name after the one of its module.
fn assets(text: &str) -> Vec<&str> {
    text.split("\"/_a/").skip(1).filter_map(|rest| rest.split(['"', '#']).next()).collect()
}

fn check(site: &Path) {
    let home = read(site, "index.html");
    assert!(home.contains("The manual</h1>") && !home.contains("nonce"), "{home}");
    assert!(home.contains("<script type=\"module\"") && home.contains("<rt-island data-i=\"/_a/"), "{home}");
    for name in assets(&home) {
        assert!(site.join("_a").join(name).is_file(), "{name}");
    }
    assert!(read(site, "posts/first/index.html").contains("first"));
    assert!(read(site, "posts/a b/index.html").contains("a b"));
    assert!(read(site, "sitemap.xml").contains("<loc>https://docs.example/posts/first</loc>"));
}

#[test]
fn a_site_is_written_as_files() {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let project = project("exported");
    let site = project.join("dist/static");
    fs::create_dir_all(&site).expect("a folder");
    fs::write(site.join("old.html"), "a page of the last time").expect("a file");
    let (is_right, said) = exported(&toolchain, &project, &[]);
    assert!(is_right, "{said}");
    check(&site);
    assert!(!site.join("old.html").exists());

    let (is_right, said) = exported(&toolchain, &project, &["--out", "public"]);
    assert!(is_right, "{said}");
    check(&project.join("public"));
}

#[test]
fn a_route_that_needs_the_server_is_refused_with_its_name() {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    for (path, text, reason) in REFUSED {
        let project = project("refused");
        fs::write(project.join(path), text).expect("the route");
        let (is_right, said) = exported(&toolchain, &project, &[]);
        assert!(!is_right && said.contains(path) && said.contains(reason), "{said}");
        assert!(!project.join("dist/static").exists(), "{said}");
    }
}
