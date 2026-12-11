//! FR-024: every row of the pinned-tools contract used by a started specification is pinned, by SHA-256 in
//! `scripts/fetch-pinned.sh`, by toolchain or Debian snapshot in the image, or by digest; rows of specifications that
//! have not started are not required yet.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::check_pinned::check;

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().expect("parent")).expect("dir");
    fs::write(full, text).expect("write");
}

fn fixture(tag: &str, contract_rows: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-pinned-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    write(&root, "specs/001-foundation/tasks.md", "- [x] T001 `a`: done (FR-001)\n");
    write(&root, "specs/002-runtime-engine/tasks.md", "- [ ] T001 `a`: not yet (FR-001)\n");
    write(&root, "specs/x/tasks.md", "- [x] T001 `a`: a folder that is not a specification\n");
    write(
        &root,
        "specs/001-foundation/contracts/pinned-tools.md",
        &format!("# Pins\n\n| Tool | Used by | Pin | Key |\n| --- | --- | --- | --- |\n{contract_rows}"),
    );
    write(
        &root,
        "scripts/fetch-pinned.sh",
        &format!(
            "PINNED=(\n  \"tool|1|x86_64|{SHA}|https://x/a\"\n  \"tool|1|aarch64|{SHA}|https://x/b\"\n  \"half|1|x86_64|{SHA}|https://x/c\"\n  \"short|1|x86_64|abc|u\"\n  \"short|1|aarch64|abc|u\"\n)\n"
        ),
    );
    write(
        &root,
        "docker/dev.Dockerfile",
        &format!(
            "FROM debian:trixie-slim@sha256:{SHA}\nARG SNAPSHOT=1\nRUN apt-get install -y --no-install-recommends \\\n  shellcheck cmake\nRUN rustup toolchain install 1.98.0 --profile minimal\n"
        ),
    );
    write(
        &root,
        "e2e/compose.yaml",
        &format!("services:\n  db:\n    image: postgres:17@sha256:{SHA}\n  bad:\n    image: redis:7\n"),
    );
    root
}

fn messages(root: &Path) -> Vec<String> {
    check(root).expect("check runs")
}

#[test]
fn every_kind_of_key_passes_when_pinned() {
    let rows = "| A | 001 | x | `fetch:tool`, `toolchain:1.98.0`, `apt:shellcheck`, `image:debian`, `image:postgres`, `none` |\n";
    let root = fixture("ok", rows);
    assert_eq!(messages(&root), Vec::<String>::new());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn rows_of_specifications_that_have_not_started_are_not_required() {
    let root = fixture("later", "| B | 002, 052 | x | `fetch:llvm-project` |\n");
    assert_eq!(messages(&root), Vec::<String>::new());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn each_missing_or_weak_pin_is_reported() {
    let rows = "| short row | 001 |\n| C | 002, 001 | x | `fetch:nope`, `fetch:half`, `fetch:short`, `toolchain:nightly`, `apt:gdb`, `image:redis`, `image:minio`, `weird:x`, plain |\n";
    let root = fixture("bad", rows);
    let found = messages(&root);
    assert_eq!(found.len(), 9, "{found:#?}");
    for needle in [
        "fetch:nope",
        "fetch:half",
        "fetch:short",
        "toolchain:nightly",
        "apt:gdb",
        "image:redis",
        "image:minio",
        "weird:x",
        "plain",
    ] {
        assert!(found.iter().any(|m| m.contains(needle)), "{needle} not reported: {found:#?}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn apt_keys_need_the_snapshot_and_a_missing_contract_is_an_error() {
    let root = fixture("snapshot", "| D | 001 | x | `apt:cmake` |\n");
    write(&root, "docker/dev.Dockerfile", "RUN apt-get install -y cmake\n");
    assert_eq!(messages(&root).len(), 1);
    write(&root, "docker/dev.Dockerfile", "ARG SNAPSHOT=1\nRUN echo cmake\n");
    assert_eq!(messages(&root).len(), 1);
    fs::remove_file(root.join("specs/001-foundation/contracts/pinned-tools.md")).expect("remove");
    assert!(check(&root).is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn this_repository_passes() {
    assert_eq!(check(&xtask::repository_root()), Ok(Vec::new()));
}
