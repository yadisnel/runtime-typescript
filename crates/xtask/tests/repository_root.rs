//! The root of the repository is that of the folder where `xtask` runs (001 FR-001).

use std::path::Path;

#[test]
fn the_root_is_the_nearest_folder_with_the_toolchain() {
    let root = xtask::repository_root();
    assert!(root.join("rust-toolchain.toml").is_file());
    assert_eq!(xtask::root_above(&root.join("crates/xtask/src")), Some(root.as_path()));
}

#[test]
fn a_folder_outside_a_repository_has_no_root() {
    assert_eq!(xtask::root_above(Path::new("/")), None);
}
