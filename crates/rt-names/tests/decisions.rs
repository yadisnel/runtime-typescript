//! Checks every constant of `rt-names` against the decisions that fix it (D-001, D-014) and the specification (001
//! FR-005), so a rename starts in the decision log.

use std::path::PathBuf;

fn decisions() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/decisions.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn section(text: &str, id: &str) -> String {
    let start = text.find(&format!("## {id}.")).unwrap_or_else(|| panic!("{id} is missing from docs/decisions.md"));
    let rest = &text[start + 3..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    rest[..end].to_owned()
}

#[test]
fn product_and_cli_names_follow_d001() {
    let d001 = section(&decisions(), "D-001");
    assert!(d001.contains(&format!("the product is {}", rt_names::PRODUCT)));
    assert!(d001.contains(&format!("its CLI is `{}`", rt_names::CLI)));
    assert!(d001.contains(&format!("manifest `{}`", rt_names::MANIFEST_FILE)));
    assert!(d001.contains(&format!("lock file `{}`", rt_names::LOCK_FILE)));
    assert!(d001.contains(&format!("`{}*`", rt_names::STD_MODULE_PREFIX)));
    assert!(d001.contains(&format!("`{}*`", rt_names::EXPERIMENTAL_MODULE_PREFIX)));
}

#[test]
fn default_registry_follows_d014() {
    let d014 = section(&decisions(), "D-014");
    assert!(d014.contains(&format!("`{}`", rt_names::DEFAULT_REGISTRY)));
}

#[test]
fn releases_follow_d030() {
    let d030 = section(&decisions(), "D-030");
    let repository =
        rt_names::RELEASES.strip_prefix("https://github.com/").and_then(|rest| rest.strip_suffix("/releases"));
    assert!(repository.is_some_and(|name| d030.contains(&format!("releases of `{name}`"))));
}

#[test]
fn reserved_prefixes_match_the_reserved_paths_contract() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/054-production-lifecycle/contracts/reserved-paths.md");
    let contract = std::fs::read_to_string(path).expect("reserved paths contract");
    assert!(contract.contains(&format!("`{}health`", rt_names::RESERVED_URL_PREFIX)));
    assert!(contract.contains(&format!("`{}<asset>`", rt_names::ASSET_URL_PREFIX)));
}

#[test]
fn targets_are_the_two_linux_targets_of_d002() {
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
