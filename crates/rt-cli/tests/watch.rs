//! `rt check --watch`: a check at the start and one after each change, until the project is gone.

use std::fs;
use std::io::{BufRead as _, BufReader};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, Stdio};

use rt_cli::watch::Files;

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str, files: &[(&str, &str)]) -> Self {
        let folder = Self(std::env::temp_dir().join(format!("rt-watch-{tag}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&folder.0);
        for (path, text) in files {
            folder.write(path, text);
        }
        folder
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        fs::write(path, text).expect("written");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const MANIFEST: &str =
    "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nlib = { path = \"../lib\" }\n";

fn watch(folder: &Path, options: &[&str]) -> (Child, BufReader<ChildStderr>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt"));
    command.args(["check", "--watch", "--color", "never"]).args(options).current_dir(folder);
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("rt runs");
    let errors = BufReader::new(child.stderr.take().expect("its errors"));
    (child, errors)
}

/// What a check prints, up to the line that says that it waits.
fn next(errors: &mut BufReader<ChildStderr>) -> String {
    let mut text = String::new();
    while !text.ends_with("waiting for changes\n") {
        assert!(errors.read_line(&mut text).expect("read") > 0, "rt ended: {text}");
    }
    text
}

#[test]
fn each_change_of_the_project_or_of_a_dependency_is_checked() {
    let root = Folder::new(
        "changes",
        &[
            ("app/rt.toml", MANIFEST),
            ("app/src/main.ts", "import { one } from \"lib\";\nexport const n: number = one;\n"),
            ("lib/rt.toml", "[package]\nname = \"lib\"\nversion = \"0.1.0\"\n"),
            ("lib/src/mod.ts", "export const one: number = 1;\n"),
        ],
    );
    let (mut child, mut errors) = watch(&root.0.join("app"), &[]);
    let right = "checked 2 modules: no errors\nwaiting for changes\n";
    assert_eq!(next(&mut errors), right);
    root.write("app/src/main.ts", "import { one } from \"lib\";\nexport const n: string = one;\n");
    assert!(next(&mut errors).contains("src/main.ts:2:14"));
    root.write("lib/src/mod.ts", "export const one: string = \"one\";\n");
    assert_eq!(next(&mut errors), right);
    root.write("app/rt.toml", "[package]\nname = 3\n");
    assert!(next(&mut errors).contains("project::manifest"));
    root.write("app/rt.toml", MANIFEST);
    assert_eq!(next(&mut errors), right);
    fs::remove_file(root.0.join("app/rt.toml")).expect("removed");
    assert_eq!(child.wait().expect("it ends").code(), Some(78));
}

#[test]
fn it_ends_when_nobody_reads() {
    let root = Folder::new(
        "reader",
        &[
            ("rt.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/main.ts", "export const n: number = 1;\n"),
        ],
    );
    let (mut child, mut errors) = watch(&root.0, &[]);
    next(&mut errors);
    drop(errors);
    root.write("src/main.ts", "export const n: string = 1;\n");
    assert_eq!(child.wait().expect("it ends").code(), Some(0));
}

#[test]
fn an_application_waits_for_every_file_beside_its_code() {
    let root = Folder::new("app", &[("src/a.ts", "1"), ("notes.txt", "1")]);
    let folders = [root.0.clone()];
    for path in ["src/logo.png", "content/one.md", "assets/font.woff2", "migrations/1.sql", "rt.toml"] {
        let before = Files::of_app(&folders);
        root.write(path, "another text");
        let changed = Files::of_app(&folders).changed_since(&before);
        assert_eq!(changed, [root.0.join(path)]);
    }
    let before = Files::of_app(&folders);
    for path in ["notes.txt", "src/.a.ts.swp", "src/a.ts~", "src/.cache/b.png", "dist/logo.png"] {
        root.write(path, "another text");
    }
    assert_eq!(Files::of_app(&folders), before);
}

#[test]
fn files_that_no_check_reads_are_not_looked_at() {
    let root = Folder::new("files", &[("src/a.ts", "1"), ("notes.md", "1"), ("target/b.ts", "1"), (".rt/c.ts", "1")]);
    let folders = [root.0.clone()];
    let before = Files::of(&folders);
    for path in ["notes.md", "target/b.ts", ".rt/c.ts"] {
        root.write(path, "another text");
    }
    assert_eq!(Files::of(&folders), before);
    for path in ["src/a.ts", "src/page.tsx", "rt.toml", "tsconfig.json"] {
        let before = Files::of(&folders);
        root.write(path, "another text");
        assert_ne!(Files::of(&folders), before, "{path}");
    }
    let before = Files::of(&folders);
    fs::remove_file(root.0.join("src/a.ts")).expect("removed");
    assert_ne!(Files::of(&folders), before);
}

#[test]
fn a_link_to_a_folder_above_is_not_followed() {
    let root = Folder::new("links", &[("src/a.ts", "1"), ("other/b.ts", "1")]);
    let folders = [root.0.join("src")];
    symlink("..", root.0.join("src/up")).expect("a link");
    symlink(".", root.0.join("src/here")).expect("a link");
    let before = Files::of(&folders);
    root.write("other/b.ts", "another text");
    assert_eq!(Files::of(&folders), before);
    // Any other link is a folder of the project.
    symlink("../other", root.0.join("src/other")).expect("a link");
    assert_eq!(Files::of(&folders).changed_since(&before), [root.0.join("src/other/b.ts")]);
}
