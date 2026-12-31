//! The programs that the strict suite and the one of the language accept. They write as they load, in place
//! of giving a text from `run`, so each one gets a `run` that waits for what it left.

use std::path::{Path, PathBuf};

/// The folders of the suites, from the one of the crates.
pub const FOLDERS: [&str; 2] = ["../rtc-tests/strict/accepted", "../rtc-tests/lang/accepted"];
/// The main file of a program with several.
const MAIN: &str = "main.ts";
/// Its timers go after all those of the programs, in the time of the tests, which nobody waits for.
const RUN: &str = "
export async function run(): Promise<string> {
  await new Promise<void>((resolve) => setTimeout(resolve, 60_000));
  return \"\";
}
";
const PLAIN_RUN: &str = "\nexport function run(): string { return \"\"; }\n";

/// Whether the program at `path` is one of them.
pub fn is_script(path: &Path) -> bool {
    path.ancestors().any(|folder| folder.ends_with("accepted"))
}

/// Whether the program at `path` has a `debugger`, for which a release build has no code.
pub fn has_debugger(path: &Path) -> bool {
    is_script(path) && std::fs::read_to_string(path).is_ok_and(|text| text.contains("debugger;"))
}

/// The programs of `folder`: its files, and the main one of each folder in it.
pub fn all(folder: &Path) -> Vec<PathBuf> {
    let mains = super::folders_of(folder).into_iter().map(|folder| folder.join(MAIN));
    super::files(folder, "ts").into_iter().chain(mains).collect()
}

/// The files of TypeScript of `folder` and of the folders in it.
fn modules(folder: &Path) -> Vec<PathBuf> {
    let inner = super::folders_of(folder).into_iter().flat_map(|folder| modules(&folder));
    let own = ["ts", "tsx"].into_iter().flat_map(|extension| super::files(folder, extension));
    own.chain(inner).collect()
}

/// The program at `path`, with its other files and its `run`.
pub fn text(path: &Path) -> String {
    let read = |path: &Path| std::fs::read_to_string(path).expect("a file of the program");
    let mut main = read(path);
    // A program of the differential corpora has one, and prints what it gives.
    if main.contains("function run(") {
        return main;
    }
    let is_waiting = ["Promise", "await", "setTimeout"].iter().any(|word| main.contains(word));
    main.push_str(if is_waiting { RUN } else { PLAIN_RUN });
    if !path.ends_with(MAIN) {
        return main;
    }
    let folder = path.parent().expect("the folder of the program");
    let others = modules(folder).into_iter().filter(|other| other != path);
    let part = |name: &str, text: &str| format!("// @filename: {name}\n{text}\n");
    let name = |other: &Path| other.strip_prefix(folder).expect("a file of the folder").to_string_lossy().into_owned();
    let others = others.map(|other| part(&name(&other), &read(&other)));
    others.fold(part(MAIN, &main), |all, other| all + &other)
}

/// What the program at `path` writes in the standard output.
pub fn expected(path: &Path) -> String {
    let path = if path.ends_with(MAIN) { path.parent().expect("the folder of the program") } else { path };
    let text = std::fs::read_to_string(path.with_extension("out")).expect("what the program writes");
    super::comparable(&text, "")
}
