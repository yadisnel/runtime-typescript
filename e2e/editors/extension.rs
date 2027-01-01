//! The extension of VS Code with the `rt lsp` of an installed toolchain: each session does what a person does in the
//! editor and writes what the editor shows. `window.mjs` runs in a window of VS Code. `session.mjs` runs in Node.js, with
//! `vscode.mjs` in place of the editor.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done, root};

const MANIFEST: &str = "[package]\nname = \"edited\"\nversion = \"0.1.0\"\n";
const SHAPES: &str = "\
export interface Shape {
  size: number;
}

export function area(shape: Shape): number {
  return shape.size * shape.size;
}
";
const MAIN: &str = "\
import { area, type Shape } from \"./shapes.ts\";

const square: Shape = { size: 2 };
export const total = area(square) + square.size;
export var limit = 1;
";
/// What each session writes.
const SHOWN: &str = "\
problem rt strict::var 5
fixed: export let limit = 1;
hover: true
definition: shapes.ts:5
references: main.ts:1 main.ts:4 shapes.ts:5
completion: size
another program wrote the file: no problem
name to change: area
renamed: 2,1
formatted: true
after a restart: shapes.ts:5
task: test (edited)
";
/// How many seconds the window may be open.
const PATIENCE: &str = "300";

/// The program that `scripts/fetch-pinned.sh` pins as `name`, unpacked in `folder`.
fn pinned(name: &str, folder: &Path) {
    let mut fetch = Command::new(root().join("scripts/fetch-pinned.sh"));
    let archive = String::from_utf8(done(fetch.arg(name).arg(folder)).stdout).expect("a path");
    done(Command::new("tar").args(["--strip-components=1", "-xf"]).arg(archive.trim()).arg("-C").arg(folder));
}

/// A project to edit, in a folder of its own in `folder`.
fn project(folder: &Path) -> PathBuf {
    let project = folder.join("edited");
    fs::create_dir_all(project.join("src")).expect("a folder");
    for (name, text) in [("rt.toml", MANIFEST), ("src/shapes.ts", SHAPES), ("src/main.ts", MAIN)] {
        fs::write(project.join(name), text).expect("a file of the project");
    }
    project
}

#[test]
fn a_person_edits_a_project_with_the_extension() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let node = folder.join("node");
    pinned("node", &node);

    let mut session = Command::new(node.join("bin/node"));
    session.arg(root().join("e2e/editors/session.mjs")).arg(root().join("editors/vscode")).arg(project(folder));
    let output = done(session.arg(toolchain.rt().get_program()));

    assert_eq!(String::from_utf8_lossy(&output.stdout), SHOWN, "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_person_edits_a_project_in_a_window_of_vs_code() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let (editor, window) = (folder.join("vscode"), folder.join("window"));
    pinned("vscode", &editor);
    let (user, shown) = (window.join("user"), window.join("shown.txt"));
    fs::create_dir_all(user.join("User")).expect("a folder");
    let rt = toolchain.rt().get_program().to_string_lossy().into_owned();
    let settings = format!("{{\"rt.path\": {rt:?}, \"telemetry.telemetryLevel\": \"off\", \"update.mode\": \"none\"}}");
    fs::write(user.join("User/settings.json"), settings).expect("the settings of the editor");

    let mut session = Command::new("timeout");
    session.args([PATIENCE, "xvfb-run", "--auto-servernum"]).arg(editor.join("code")).env("RT_SHOWN", &shown);
    // The tests run as root in a container, where the sandbox of the editor does not start.
    session.args(["--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage"]);
    session.args(["--disable-workspace-trust", "--skip-welcome", "--skip-release-notes", "--disable-updates"]);
    // The editor has its own answers about TypeScript.
    session.args(["--disable-extension", "vscode.typescript-language-features"]);
    let folders = [
        ("user-data-dir", user),
        ("extensions-dir", window.join("extensions")),
        ("extensionDevelopmentPath", root().join("editors/vscode")),
        ("extensionTestsPath", root().join("e2e/editors/window.mjs")),
    ];
    session.args(folders.map(|(name, path)| format!("--{name}={}", path.display())));
    let output = done(session.arg(project(&window)));

    let shown = fs::read_to_string(shown).unwrap_or_default();
    assert_eq!(shown, SHOWN, "{}", String::from_utf8_lossy(&output.stderr));
}
