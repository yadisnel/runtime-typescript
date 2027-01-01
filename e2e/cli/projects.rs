//! A project of each template is right from the first moment, on both targets.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, done, root};
use rt_names::{LINUX_ARM64, LINUX_X64};

/// The templates of `rt new`.
const TEMPLATES: [&str; 3] = ["minimal", "api", "fullstack"];
/// The commands that find what is wrong in a project.
const CHECKS: [&str; 5] = ["check --deny-warnings", "check --security", "fmt --check", "lint --deny-warnings", "test"];

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    for target in [LINUX_ARM64, LINUX_X64] {
        toolchain.add(target);
    }
    toolchain
});

/// A new project of `template` in the folder `place`, and the folder of the project.
fn project(place: &str, template: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("projects").join(place);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run");
    }
    fs::create_dir_all(&folder).expect("a folder");
    done(TOOLCHAIN.rt().args(["new", "site", "--no-git", "--template", template]).current_dir(&folder));
    folder.join("site")
}

fn rt(project: &Path, line: &str) {
    done(TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(project));
}

#[test]
fn a_project_of_each_template_has_nothing_wrong() {
    for template in TEMPLATES {
        let project = project(template, template);
        for line in CHECKS {
            rt(&project, line);
        }
        for target in [LINUX_ARM64, LINUX_X64] {
            rt(&project, &format!("build --target {} --out {}", target.name, target.name));
            assert!(project.join(target.name).join("site").is_file(), "{template} for {}", target.name);
        }
    }
}

#[test]
fn the_help_names_every_template() {
    let help = done(TOOLCHAIN.rt().args(["help", "new"])).stdout;
    let help = String::from_utf8(help).expect("a text");
    let line = help.lines().find(|line| line.contains("--template")).expect("the option of the templates");
    let (_, names) = line.rsplit_once(": ").expect("the names after a colon");
    assert_eq!(names.split(", ").collect::<Vec<_>>(), TEMPLATES);
}

/// The blocks of code of `page` in the language `language`, each with the line before it.
fn blocks<'t>(page: &'t str, language: &str) -> Vec<(&'t str, &'t str)> {
    let opening = format!("\n\n```{language}\n");
    let places = page.match_indices(&opening).map(|(at, _)| at);
    places
        .map(|at| {
            let code = &page[at + opening.len()..];
            let before = page[..at].rsplit('\n').next().expect("a line");
            (before, &code[..code.find("```").expect("the end of the block")])
        })
        .collect()
}

fn page(path: &str) -> String {
    fs::read_to_string(root().join(path)).expect("a page of the documentation")
}

/// Checks that `source` has each part of `code`, which blank lines divide.
fn has_parts(source: &str, code: &str) {
    for part in code.split("\n\n") {
        assert!(source.contains(part.trim_end()), "the code is not that of the page:\n{part}");
    }
}

/// A page that says "Write `a file`:" has the file after it, and the other blocks are parts of files that are there.
#[test]
fn the_first_steps_of_the_documentation_work() {
    let page = page("docs/getting-started.md");
    let project = project("first-steps", "api");
    let mut written = 0;
    for (before, code) in blocks(&page, "ts") {
        if let Some((_, path)) = before.split_once("rite `") {
            let path = project.join(path.trim_end_matches("`:"));
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, code).expect("a file of the page");
            written += 1;
        } else {
            let item = fs::read_to_string(project.join("src/routes/api/items/[id].ts")).expect("the route of an item");
            has_parts(&item, code);
        }
    }
    assert_eq!(written, 2);
    for line in CHECKS {
        rt(&project, line);
    }
    rt(&project, "build");
    let server = Server::run(Command::new(project.join("dist/site")).current_dir(&project), &[]);
    let shell = blocks(&page, "sh").into_iter().map(|(_, code)| code).filter(|code| code.starts_with("curl"));
    let asked = shell.map(|code| {
        let code = code.replace("localhost:3000", &server.address.to_string()).replace("curl ", "curl -sS --fail ");
        String::from_utf8(done(Command::new("sh").args(["-ec", &code])).stdout).expect("a text")
    });
    // The fields go in the order that their type declares them in, and that of the route has the ones of a new item first.
    let (item, read) = (r#"{"id":1,"name":"tea","units":2}"#, r#"{"name":"tea","units":2,"id":1}"#);
    assert_eq!(asked.collect::<Vec<_>>(), [format!("{item}{read}"), format!("[{item}]")]);
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn the_code_of_the_first_page_works() {
    let page = page("README.md");
    let project = project("first-page", "api");
    copy_folder(&root().join("examples/rest-api"), &project);
    let path = project.join("src/routes/books/[id].ts");
    let route = fs::read_to_string(&path).expect("the route of a book");
    let code: Vec<&str> = blocks(&page, "ts").into_iter().map(|(_, code)| code).collect();
    let books = fs::read_to_string(project.join("src/books.ts")).expect("the module of the books");
    // The example has a name for the type of its parameters.
    has_parts(&(books + &route.replace("Ctx<Params>", "Ctx<{ id: i32 }>")), code[1]);
    fs::write(path, code[0]).expect("the file of the page");
    rt(&project, "check");
}
