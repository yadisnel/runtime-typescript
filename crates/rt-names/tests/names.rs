//! The names of the product, which programs, files and addresses of its users have: a change of one breaks them.

use std::path::PathBuf;

#[test]
fn the_names_of_the_product_are_stable() {
    assert_eq!((rt_names::PRODUCT, rt_names::CLI), ("rt", "rt"));
    assert_eq!((rt_names::MANIFEST_FILE, rt_names::LOCK_FILE), ("rt.toml", "rt.lock"));
    assert_eq!((rt_names::STD_MODULE_PREFIX, rt_names::EXPERIMENTAL_MODULE_PREFIX), ("rt:", "rtx:"));
}

#[test]
fn the_default_registry_and_the_releases_are_addresses() {
    assert!(rt_names::DEFAULT_REGISTRY.starts_with("https://") && !rt_names::DEFAULT_REGISTRY.ends_with('/'));
    let repository =
        rt_names::RELEASES.strip_prefix("https://github.com/").and_then(|rest| rest.strip_suffix("/releases"));
    assert!(repository.is_some_and(|name| name.split('/').count() == 2));
}

#[test]
fn reserved_prefixes_match_the_reserved_paths_contract() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/reserved-paths.md");
    let contract = std::fs::read_to_string(path).expect("reserved paths contract");
    assert!(contract.contains(&format!("`{}health`", rt_names::RESERVED_URL_PREFIX)));
    assert!(contract.contains(&format!("`{}<asset>`", rt_names::ASSET_URL_PREFIX)));
}

#[test]
fn the_targets_are_two_of_linux() {
    let names: Vec<&str> = rt_names::TARGETS.iter().map(|target| target.name).collect();
    assert_eq!(names, ["linux-x64", "linux-arm64"]);
    for target in rt_names::TARGETS {
        assert!(target.musl_triple.ends_with("-unknown-linux-musl"));
        assert!(target.gnu_triple.ends_with("-unknown-linux-gnu"));
        assert_eq!(rt_names::Target::from_name(target.name), Some(*target));
    }
    assert_eq!(rt_names::Target::from_name("windows-x64"), None);
}

#[test]
fn prefixes_and_environment_are_stable() {
    assert_eq!(rt_names::CRATE_MODULE_PREFIX, "crate:");
    assert_eq!(rt_names::ENV_PREFIX, "RT_");
    assert!(rt_names::env_var("LOG").starts_with(rt_names::ENV_PREFIX));
    assert_eq!(rt_names::env_var("LOG"), "RT_LOG");
}
