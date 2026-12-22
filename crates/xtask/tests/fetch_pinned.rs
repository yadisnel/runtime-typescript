//! FR-014: `scripts/fetch-pinned.sh` gives a whole file to each of the processes that ask for it at once. A `curl` of
//! the test writes half of the file, waits and writes the rest, so that the others find it half written.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SLOW_CURL: &str = concat!(
    "#!/usr/bin/env bash\nwhile [[ $# -gt 1 ]]; do [[ $1 == -o ]] && out=$2; shift; done\n",
    "printf half > \"$out\"\nsleep 0.4\nprintf \"$CONTENTS\" >> \"$out\"\n",
);
/// The SHA-256 of `half and half`.
const SHA: &str = "c26d7757b5540ad43f288bc4d70a80e2f57e737b368103aebe1487738599b8bd";

fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-fetch-{tag}-{}", std::process::id()));
    fs::create_dir_all(root.join("bin")).expect("a folder");
    let script = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fetch-pinned.sh"));
    let script = script.expect("the script");
    let (before, rest) = script.split_once("PINNED=(\n").expect("the table");
    let (_, after) = rest.split_once("\n)\n").expect("the end of the table");
    let row = format!("  \"tool|1|x86_64|{SHA}|https://example.invalid/tool.zip\"");
    fs::write(root.join("fetch.sh"), format!("{before}PINNED=(\n{row}\n)\n{after}")).expect("the script");
    fs::write(root.join("bin/curl"), SLOW_CURL).expect("curl");
    fs::set_permissions(root.join("bin/curl"), fs::Permissions::from_mode(0o755)).expect("an executable");
    root
}

fn fetch(root: &Path, contents: &str) -> std::process::Child {
    let path = format!("{}:{}", root.join("bin").display(), std::env::var("PATH").expect("a PATH"));
    Command::new("bash")
        .arg(root.join("fetch.sh"))
        .args(["tool", &root.join("out").display().to_string(), "x86_64"])
        .env("PATH", path)
        .env("CONTENTS", contents)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bash")
}

fn files(root: &Path) -> Vec<String> {
    let entries = fs::read_dir(root.join("out")).expect("the folder");
    entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect()
}

#[test]
fn processes_that_download_at_once_each_get_the_whole_file() {
    let root = fixture("race");
    let started: Vec<_> = (0..4)
        .map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(120));
            fetch(&root, " and half")
        })
        .collect();
    let done: Vec<Output> = started.into_iter().map(|child| child.wait_with_output().expect("an end")).collect();
    for output in &done {
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let file = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        assert_eq!(fs::read_to_string(file).expect("the file"), "half and half");
    }
    assert_eq!(files(&root), ["tool.zip"]);
    fs::remove_dir_all(root).expect("the folder of the test");
}

#[test]
fn a_file_with_another_sum_is_refused_and_not_left() {
    let root = fixture("sum");
    let output = fetch(&root, " of another").wait_with_output().expect("an end");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("differs from the pinned"));
    assert_eq!(files(&root), Vec::<String>::new());
    fs::remove_dir_all(root).expect("the folder of the test");
}
