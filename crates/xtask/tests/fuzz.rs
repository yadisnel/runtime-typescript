//! FR-023 and SC-005 with the real tools: libFuzzer, built from the pinned LLVM sources, finds a crash planted in a
//! fixture parser within 60 s; the minimized input is saved as a regression and the replay fails on it until the
//! parser is fixed. An input that runs past the time limit is a failure too, saved and replayed the same way.

use std::fs;
use std::path::Path;

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().expect("parent")).expect("dir");
    fs::write(full, text).expect("write");
}

#[test]
fn a_planted_crash_is_found_minimized_and_replayed() {
    let root = std::env::temp_dir().join(format!("rt-fuzz-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    write(
        &root,
        "crates/planted/Cargo.toml",
        "[package]\nname = \"planted\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    // A header read byte by byte, as parsers do; libFuzzer sees each comparison through `trace-compares`.
    let parser = "pub fn parse(data: &[u8]) -> usize {\n    if let [b'F', b'U', b'Z', b'Z', b'!', ..] = data {\n        panic!(\"planted\");\n    }\n    data.len()\n}\n";
    write(&root, "crates/planted/src/lib.rs", parser);
    write(
        &root,
        "fuzz/targets/planted.rs",
        "//! crates: planted\n\npub fn fuzz(data: &[u8]) {\n    let _ = planted::parse(data);\n}\n",
    );
    write(&root, "fuzz/corpus/planted/seed", "FU");
    let cache = xtask::repository_root().join("target/fuzz/libfuzzer");
    let targets = xtask::fuzz::targets(&root).expect("targets");
    assert_eq!(targets, ["planted"]);
    let start = std::time::Instant::now();
    let error = xtask::fuzz::run(&root, &cache, "planted", 60).expect_err("the planted crash is found");
    assert!(start.elapsed().as_secs() < 120, "took {:?}", start.elapsed());
    assert!(error.contains("fuzz/regressions/planted/"), "{error}");
    let saved: Vec<_> = fs::read_dir(root.join("fuzz/regressions/planted")).expect("regressions").flatten().collect();
    assert_eq!(saved.len(), 1);
    assert!(fs::read(saved[0].path()).expect("input").starts_with(b"FUZZ!"));
    assert!(xtask::fuzz::replay(&root, "planted").is_err());
    write(&root, "crates/planted/src/lib.rs", "pub fn parse(data: &[u8]) -> usize {\n    data.len()\n}\n");
    assert_eq!(xtask::fuzz::replay(&root, "planted"), Ok(()));
    assert_eq!(xtask::fuzz::run(&root, &cache, "planted", 2), Ok(()));
    assert!(xtask::fuzz::run(&root, &cache, "missing", 1).is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_planted_hang_is_found_saved_and_replayed() {
    let root = std::env::temp_dir().join(format!("rt-fuzz-hang-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    write(&root, "crates/slow/Cargo.toml", "[package]\nname = \"slow\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    let parser = "pub fn parse(data: &[u8]) -> usize {\n    if let [b'S', b'L', b'O', b'W', ..] = data {\n        std::thread::sleep(std::time::Duration::from_secs(3));\n    }\n    data.len()\n}\n";
    write(&root, "crates/slow/src/lib.rs", parser);
    write(
        &root,
        "fuzz/targets/slow.rs",
        "//! crates: slow\n\npub fn fuzz(data: &[u8]) {\n    let _ = slow::parse(data);\n}\n",
    );
    write(&root, "fuzz/corpus/slow/seed", "SL");
    let cache = xtask::repository_root().join("target/fuzz/libfuzzer");
    let error = xtask::fuzz::run_limited(&root, &cache, "slow", 60, 1).expect_err("the planted hang is found");
    assert!(error.contains("more than 1 s") && error.contains("fuzz/regressions/slow/"), "{error}");
    let saved: Vec<_> = fs::read_dir(root.join("fuzz/regressions/slow")).expect("regressions").flatten().collect();
    assert_eq!(saved.len(), 1);
    assert!(fs::read(saved[0].path()).expect("input").starts_with(b"SLOW"));
    assert!(xtask::fuzz::replay_limited(&root, "slow", 1).is_err(), "the replay fails on the slow input");
    assert_eq!(xtask::fuzz::replay_limited(&root, "slow", 10), Ok(()), "within a larger limit it passes");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn what_a_target_prepares_counts_as_time_of_no_input() {
    let root = std::env::temp_dir().join(format!("rt-fuzz-prepared-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let target = "//! crates:\n\nstatic READY: std::sync::OnceLock<()> = std::sync::OnceLock::new();\n\n/// Takes three seconds.\npub fn prepare() {\n    std::thread::sleep(std::time::Duration::from_secs(3));\n    READY.set(()).expect(\"once\");\n}\n\npub fn fuzz(_: &[u8]) {\n    assert!(READY.get().is_some(), \"the target is not prepared\");\n}\n";
    write(&root, "fuzz/targets/prepared.rs", target);
    write(&root, "fuzz/corpus/prepared/seed", "seed");
    let cache = xtask::repository_root().join("target/fuzz/libfuzzer");
    assert_eq!(xtask::fuzz::replay_limited(&root, "prepared", 1), Ok(()));
    assert_eq!(xtask::fuzz::run_limited(&root, &cache, "prepared", 2, 1), Ok(()));
    let _ = fs::remove_dir_all(root);
}
