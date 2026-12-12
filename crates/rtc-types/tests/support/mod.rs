//! What the tests over the rt corpus share: the programs of a milestone and their files.

use std::path::{Path, PathBuf};

/// The programs of `crates/rtc-tests/types/<milestone>`, in name order.
pub fn programs(milestone: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/types").join(milestone);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the corpus")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ts" || e == "tsx"))
        .collect();
    out.sort();
    out
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text under the program's own name.
pub fn files(name: &str, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(file) = line.trim().strip_prefix("// @filename:") {
            out.push((file.trim().to_owned(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
        } else {
            out.push((name.to_owned(), line.to_owned()));
        }
    }
    out
}
