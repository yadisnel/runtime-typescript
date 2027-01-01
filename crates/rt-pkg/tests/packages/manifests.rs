//! What a manifest asks of its dependencies.

use std::path::Path;

use rt_pkg::manifest::Manifest;
use rt_pkg::name::{is_name, parts};
use rt_pkg::wanted::{Origin, Reference};

use rt_pkg_test::{Folder, told};

fn read(text: &str) -> Manifest {
    Manifest::parse(text, "rt.toml").map_err(|trouble| told(&trouble)).expect(text)
}

fn one(value: &str) -> Result<(Origin, String, String), String> {
    let text = format!("[dependencies]\na = {value}\n");
    let manifest = Manifest::parse(&text, "rt.toml").map_err(|trouble| told(&trouble))?;
    let (_, wanted) = &manifest.needs[0];
    Ok((wanted.origin.clone(), wanted.requirement.text.clone(), wanted.to_string()))
}

#[test]
fn each_form_of_a_dependency_is_read_and_written() {
    let text = |text: &str| text.to_owned();
    let git = |reference| Origin::Git(text("https://x/p"), reference);
    for (value, origin, requirement) in [
        ("\"^2.1\"", Origin::Registry(None), "^2.1"),
        ("{ version = \"1\", registry = \"own\" }", Origin::Registry(Some(text("own"))), "1"),
        ("{ path = \"../a\" }", Origin::Path(text("../a")), "*"),
        ("{ version = \"1\", path = \"../a\" }", Origin::Path(text("../a")), "1"),
        ("{ git = \"https://x/p\" }", git(Reference::Head), "*"),
        ("{ git = \"https://x/p\", tag = \"v1\" }", git(Reference::Tag(text("v1"))), "*"),
        ("{ git = \"https://x/p\", rev = \"abc1234\" }", git(Reference::Revision(text("abc1234"))), "*"),
        ("{ git = \"https://x/p\", branch = \"b\" }", git(Reference::Branch(text("b"))), "*"),
        ("{ workspace = true }", Origin::Workspace, "*"),
        ("{ crate = \"0.5\" }", Origin::Crate, "0.5"),
        ("{ crate = \">=1.2, <1.5\" }", Origin::Crate, ">=1.2, <1.5"),
    ] {
        let (found, asked, written) = one(value).expect(value);
        assert_eq!((found, asked.as_str(), written.as_str()), (origin.clone(), requirement, value), "{value}");
    }
}

#[test]
fn a_dependency_that_makes_no_sense_says_why() {
    for (value, why) in [
        ("1", "is a version or a table"),
        ("\"new\"", "asks for \"new\""),
        ("{ versions = \"1\" }", "has no key `versions`"),
        ("{ registry = \"x\" }", "has no `version`"),
        ("{ path = \"a\", git = \"b\" }", "has `path` and `git`"),
        ("{ version = \"1\", tag = \"v1\" }", "has `tag` without `git`"),
        ("{ git = \"b\", tag = \"v1\", rev = \"x\" }", "more than one of"),
        ("{ workspace = false }", "true or is not there"),
        ("{ path = \"\" }", "has `path`, which is a text"),
        ("{ crate = 5 }", "has `crate`, which is a text"),
        ("{ crate = \"new\" }", "asks for \"new\""),
        ("{ crate = \"1\", version = \"1\" }", "has `version`"),
        ("{ path = \"a\", registry = \"b\" }", "has `registry` and another place"),
    ] {
        let found = one(value).expect_err(value);
        assert!(found.starts_with("project::manifest: `a` ") && found.contains(why), "{value}: {found}");
    }
}

#[test]
fn a_manifest_gives_what_the_resolver_reads() {
    let manifest = read(
        "[package]\nname = \"@acme/app\"\nversion = \"1.2.3\"\nrt = \">=0.0\"\n\n[dependencies]\na = \"1\"\n\n\
         [dependencies.policy]\nvendor = \"vendor\"\n\n[dev-dependencies]\nb = \"2\"\n\n\
         [registries]\nown = \"https://own.example\"\n",
    );
    let (name, version) = manifest.package.clone().expect("a package");
    assert_eq!((name.as_str(), version.to_string().as_str()), ("@acme/app", "1.2.3"));
    assert_eq!((manifest.needs.len(), manifest.dev_needs[0].0.as_str()), (1, "b"));
    assert_eq!(
        (manifest.vendor.as_deref(), manifest.rt.as_ref().map(|rt| rt.text.as_str())),
        (Some("vendor"), Some(">=0.0"))
    );
    assert_eq!(manifest.registry(Some("own")), Some("https://own.example"));
    assert_eq!((manifest.registry(Some("none")), manifest.registry(None)), (None, Some(rt_names::DEFAULT_REGISTRY)));
    assert!(Manifest::parse("[", "rt.toml").is_err());
    assert!(Manifest::parse("[package]\nname = \"a\"\nversion = \"1\"\n", "rt.toml").is_err());
    let folder = Folder::new(&[]);
    assert!(told(&rt_pkg::manifest::Local::read(&folder.0).expect_err("none")).starts_with("cannot read `"));
    assert!(rt_pkg::manifest::Local::read(Path::new("/none")).is_err());
}

#[test]
fn a_name_may_have_a_scope() {
    assert!(["dates", "a1-b", "@acme/dates"].into_iter().all(is_name));
    assert!(
        ["", "1a", "A", "a_b", "@acme", "@/a", "@a/", "@a/b/c", "a/b", "../a"].into_iter().all(|name| !is_name(name))
    );
    assert_eq!((parts("@acme/dates"), parts("dates")), (("acme", "dates"), ("_", "dates")));
}

#[test]
fn a_crate_has_the_names_of_rust() {
    let named = |line: &str| Manifest::parse(&format!("[dependencies]\n{line}\n"), "rt.toml");
    assert_eq!(named("serde_json = { crate = \"1\" }").expect("a crate").needs[0].0, "serde_json");
    for line in ["serde_json = \"1\"", "Serde = { crate = \"1\" }", "\"@a/b\" = { crate = \"1\" }"] {
        assert!(told(&named(line).expect_err(line)).contains("cannot name a"), "{line}");
    }
}
