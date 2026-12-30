//! The signatures of the versions (061 FR-011): what a registry did not sign does not arrive.

use rt_pkg::resolve::Update;
use rt_pkg_test::{Folder, Registry, VERIFIED, manifest, told};

fn app(registry: &Registry, more: &str) -> Folder {
    let folder = Folder::new(&[]);
    folder.write("app/rt.toml", &(manifest("app", "1.0.0", "dates = \"1\"") + &registry.table() + more));
    folder
}

#[test]
fn the_lock_has_the_key_that_signed_each_package() {
    let registry = Registry::new();
    registry.publish("dates", "1.0.0", "");
    let folder = app(&registry, "");
    folder.session("app").ready().expect("the packages");
    let lock = folder.read("app/rt.lock");
    assert_eq!(lock.matches("\nsigner = \"ed25519:").count(), 1, "{lock}");
    assert!(!lock.contains("provenance"), "{lock}");

    // A lock without the key is not right: it is chosen again.
    let without: Vec<&str> = lock.lines().filter(|line| !line.starts_with("signer")).collect();
    folder.write("app/rt.lock", &(without.join("\n") + "\n"));
    folder.session("app").ready().expect("the packages");
    assert_eq!(folder.read("app/rt.lock"), lock);
}

#[test]
fn a_version_that_the_registry_did_not_sign_is_refused() {
    let registry = Registry::new();
    let folder = app(&registry, "");
    let refused = |why: &str| {
        let text = told(&folder.session("app").ready().expect_err("no signature"));
        assert!(text.starts_with("dep::signature: ") && text.contains(why), "{text}");
        assert!(!folder.0.join("app/rt.lock").exists());
    };
    registry.publish("dates", "1.0.0", "");
    registry.tamper("dates", "1.0.0", "\"signature\"", "\"other\"");
    refused("the version has no signature");
    registry.publish("dates", "1.0.0", "");
    registry.tamper("dates", "1.0.0", "\"unverified\"", "\"verified\"");
    refused("the signature is not of the key");
    registry.publish("dates", "1.0.0", "");
    registry.sign_again("dates", "1.0.0", 9, false);
    refused("does not publish the key");
}

#[test]
fn a_locked_package_arrives_with_the_key_of_the_lock() {
    let registry = Registry::new();
    registry.publish("dates", "1.0.0", "");
    let folder = app(&registry, "");
    folder.session("app").ready().expect("the packages");
    let lock = folder.read("app/rt.lock");
    // Another machine, whose cache is empty.
    std::fs::remove_dir_all(folder.0.join("cache")).expect("the cache");
    folder.session("app").ready().expect("the packages");
    std::fs::remove_dir_all(folder.0.join("cache")).expect("the cache");
    registry.sign_again("dates", "1.0.0", 9, true);
    let text = told(&folder.session("app").ready().expect_err("another key"));
    assert!(text.starts_with("dep::signature: ") && text.contains("as `rt.lock` says"), "{text}");
    // Whoever accepts the new key says it with an update.
    folder.session("app").update(&Update::All).expect("the packages");
    assert_ne!(folder.read("app/rt.lock"), lock);
}

#[test]
fn a_project_can_ask_for_the_provenance_of_every_package() {
    let registry = Registry::new();
    registry.publish("dates", "1.0.0", "");
    let folder = app(&registry, "\n[dependencies.policy]\nrequire_provenance = true\n");
    let text = told(&folder.session("app").ready().expect_err("no provenance"));
    assert_eq!(text, "dep::provenance: `dates` 1.0.0 has no verified provenance");
    registry.publish_with("dates", "1.0.0", "", VERIFIED);
    folder.session("app").ready().expect("the packages");
    let line = "\nprovenance = \"verified\"\n";
    assert!(folder.read("app/rt.lock").contains(line));

    // Who writes it by hand in the lock does not make it so.
    std::fs::remove_dir_all(folder.0.join("cache")).expect("the cache");
    registry.publish("dates", "1.0.0", "");
    let text = told(&folder.session("app").ready().expect_err("another provenance"));
    assert!(text.starts_with("dep::signature: ") && text.contains("as `rt.lock` says"), "{text}");
}
