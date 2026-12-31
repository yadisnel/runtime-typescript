//! The build paths: libFuzzer built into a fresh cache from the pinned sources, the errors of a failing
//! fetch or extraction, a target that does not compile, a target without a corpus, and the replay under Miri.

use std::fs;
use std::path::{Path, PathBuf};

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().expect("parent")).expect("dir");
    fs::write(full, text).expect("write");
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-fuzz-build-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn libfuzzer_builds_into_a_fresh_cache_from_the_pinned_sources() {
    let cache = temp("cache");
    let archive = xtask::libfuzzer::ensure(&xtask::repository_root(), &cache).expect("libFuzzer builds");
    assert!(fs::metadata(&archive).expect("archive").len() > 100_000);
    assert_eq!(xtask::libfuzzer::ensure(&xtask::repository_root(), &cache), Ok(archive));
    let _ = fs::remove_dir_all(cache);
}

#[test]
fn a_failing_fetch_or_extraction_is_reported() {
    let repo = temp("repo");
    write(&repo, "scripts/fetch-pinned.sh", "#!/usr/bin/env bash\necho 'no network' >&2\nexit 1\n");
    let error = xtask::libfuzzer::ensure(&repo, &repo.join("cache")).expect_err("fetch fails");
    assert!(error.contains("fetch failed: no network"), "{error}");
    write(&repo, "scripts/fetch-pinned.sh", "#!/usr/bin/env bash\necho /no/such/archive.tar.xz\n");
    let error = xtask::libfuzzer::ensure(&repo, &repo.join("cache")).expect_err("tar fails");
    assert!(error.contains("tar failed"), "{error}");
    let _ = fs::remove_dir_all(repo);
}

#[test]
fn targets_that_do_not_build_or_have_no_corpus_and_the_miri_replay() {
    let root = temp("targets");
    let cache = xtask::repository_root().join("target/fuzz/libfuzzer");
    write(&root, "crates/ok/Cargo.toml", "[package]\nname = \"ok\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(&root, "crates/ok/src/lib.rs", "pub fn len(data: &[u8]) -> usize {\n    data.len()\n}\n");
    write(&root, "fuzz/targets/broken.rs", "//! crates: ok\n\npub fn fuzz(data: &[u8]) {\n    ok::missing(data);\n}\n");
    write(
        &root,
        "fuzz/targets/plain.rs",
        "//! crates: ok\n\npub fn fuzz(data: &[u8]) {\n    let _ = ok::len(data);\n}\n",
    );
    write(&root, "fuzz/regressions/plain/one", "abc");
    let error = xtask::fuzz::run(&root, &cache, "broken", 1).expect_err("does not build");
    assert!(error.contains("failed to build"), "{error}");
    assert_eq!(xtask::fuzz::run(&root, &cache, "plain", 1), Ok(()));
    assert_eq!(xtask::fuzz::replay_miri(&root, "plain"), Ok(()));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn miri_replays_the_targets_that_load_no_machine_code() {
    let root = temp("miri-targets");
    write(&root, "fuzz/targets/compiled.rs", "//! crates: rt-abi, rtc-codegen-harness\n");
    write(&root, "fuzz/targets/plain.rs", "//! crates: rt-abi\n");
    assert_eq!(xtask::fuzz::miri_targets(&root), Ok(vec!["plain".to_owned()]));
    fs::write(root.join("fuzz/targets/binary.rs"), [0xFF]).expect("write");
    let error = xtask::fuzz::miri_targets(&root).expect_err("a target is a text");
    assert!(error.contains("binary.rs"), "{error}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn every_target_names_crates_of_the_workspace_and_has_seeds() {
    let root = xtask::repository_root();
    let targets = xtask::fuzz::targets(&root).expect("the targets");
    assert!(!targets.is_empty());
    for name in targets {
        let source = fs::read_to_string(root.join(format!("fuzz/targets/{name}.rs"))).expect("a target");
        for krate in xtask::fuzz::crates_of(&source) {
            assert!(root.join("crates").join(&krate).join("Cargo.toml").is_file(), "{name} names `{krate}`");
        }
        let seeds = fs::read_dir(root.join("fuzz/corpus").join(&name)).expect("a folder of seeds");
        assert!(seeds.count() > 0, "{name} has no seeds");
    }
}
