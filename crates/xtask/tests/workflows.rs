//! FR-016: an action pinned by tag fails `check-workflows`; SHA-pinned workflows reach `actionlint`.

use std::fs;
use std::path::Path;

use xtask::gates::{Shell, Step};
use xtask::{Error, run_in};

struct Record(Vec<String>);

impl Shell for Record {
    fn run(&mut self, step: &Step) -> Result<bool, String> {
        self.0.push(step.line());
        Ok(true)
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().expect("parent")).expect("dir");
    fs::write(full, text).expect("write");
}

#[test]
fn a_tag_pinned_action_fails_and_sha_pinned_ones_go_to_actionlint() {
    let root = std::env::temp_dir().join(format!("rt-workflows-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let args = vec!["check-workflows".to_owned()];
    let mut shell = Record(Vec::new());
    assert_eq!(run_in(&root, &mut shell, &args), Ok(()));
    assert!(shell.0.is_empty());
    write(&root, ".github/workflows/ci.yml", "jobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n");
    write(&root, ".github/workflows/notes.txt", "uses: x@y\n");
    let error = run_in(&root, &mut shell, &args).expect_err("tag pin");
    assert!(matches!(&error, Error::Failed(m) if m.contains("1 findings")), "{error:?}");
    write(
        &root,
        ".github/workflows/ci.yml",
        "jobs:\n  a:\n    steps:\n      - uses: actions/checkout@08eba0b27e820071cde6df949e0beb9ba4906955 # v4\n",
    );
    assert_eq!(run_in(&root, &mut shell, &args), Ok(()));
    assert_eq!(shell.0, ["actionlint .github/workflows/ci.yml"]);
    let _ = fs::remove_dir_all(root);
}
