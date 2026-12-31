//! The extension of VS Code with the `rt lsp` of an installed toolchain. `session.mjs` loads it in Node.js, does what a
//! person does in the editor and prints what the editor would show; `vscode.mjs` is there in place of the editor.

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
/// What the session prints.
const SHOWN: &str = "\
problem rt strict::var 5
fixed: export let limit = 1;
hover: true
definition: shapes.ts:5
references: main.ts:1 main.ts:4 shapes.ts:5
completion: size
renamed: 2,1
formatted: true
after a restart: shapes.ts:5
task: test (edited)
";

/// The Node.js that `scripts/fetch-pinned.sh` pins, unpacked in `folder`.
fn node(folder: &Path) -> PathBuf {
    let mut fetch = Command::new(root().join("scripts/fetch-pinned.sh"));
    let archive = String::from_utf8(done(fetch.arg("node").arg(folder)).stdout).expect("a path");
    done(Command::new("tar").args(["--strip-components=1", "-xJf"]).arg(archive.trim()).arg("-C").arg(folder));
    folder.join("bin/node")
}

#[test]
fn a_person_edits_a_project_with_the_extension() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let project = folder.join("edited");
    fs::create_dir_all(project.join("src")).expect("a folder");
    for (name, text) in [("rt.toml", MANIFEST), ("src/shapes.ts", SHAPES), ("src/main.ts", MAIN)] {
        fs::write(project.join(name), text).expect("a file of the project");
    }

    let mut session = Command::new(node(&folder.join("node")));
    session.arg(root().join("e2e/editors/session.mjs")).arg(root().join("editors/vscode")).arg(&project);
    let output = done(session.arg(toolchain.rt().get_program()));

    assert_eq!(String::from_utf8_lossy(&output.stdout), SHOWN, "{}", String::from_utf8_lossy(&output.stderr));
}
