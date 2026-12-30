//! The client of a registry: versions, archives and advisories, with the network and without it.

use rt_pkg::prepare::Options;
use rt_pkg::registry::{Found, Registries, SIGNATURE, Severity};
use rt_pkg::verify::Compiled;
use rt_pkg::version::Version;

use rt_pkg_test::{Folder, Registry, files, serve, told};

fn registries(folder: &Folder, is_offline: bool) -> Registries {
    let Options { cache, .. } = folder.options();
    Registries::new(cache, is_offline)
}

#[test]
fn a_registry_says_the_versions_of_a_package() {
    let (folder, registry) = (Folder::new(&[]), Registry::new());
    registry.publish("dates", "1.0.0", "");
    registry.publish_with("@acme/dates", "2.0.0", "dates = \"^1\"", ",\"rt\":\">=0.0\",\"yanked\":true");
    let mut open = registries(&folder, false);
    let found = open.releases(&registry.address, "@acme/dates").expect("an answer").expect("a package");
    assert_eq!(registry.asked(), ["/api/v1/packages/acme/dates"]);
    assert_eq!((found.len(), found[0].version.to_string().as_str(), found[0].is_yanked), (1, "2.0.0", true));
    assert_eq!((found[0].rt.text.as_str(), found[0].needs[0].0.as_str()), (">=0.0", "dates"));
    assert!(open.releases(&registry.address, "none").expect("an answer").is_none());
    let plain = open.releases(&registry.address, "dates").expect("an answer").expect("a package");
    assert!(!plain[0].is_yanked && plain[0].rt.range.contains(&Version::new([9; 3])));
    assert!(registry.asked().contains(&"/api/v1/packages/_/dates".to_owned()));

    // What it said stays for the time without a network.
    let mut offline = registries(&folder, true);
    assert_eq!(offline.releases(&registry.address, "dates").expect("the cache"), Some(plain));
    let missing = offline.releases(&registry.address, "none").expect_err("not in the cache");
    let wanted =
        format!("dep::source: `none` of `{}` is not in the cache, and `--offline` was given", registry.address);
    assert_eq!(told(&missing), wanted);
    assert!(offline.archive(&registry.address, "dates", "1.0.0", "sha256:0").is_err());
    assert_eq!(registry.asked(), Vec::<String>::new());
}

#[test]
fn an_archive_is_the_one_of_its_checksum() {
    let (folder, registry) = (Folder::new(&[]), Registry::new());
    registry.publish("dates", "1.0.0", "");
    let mut open = registries(&folder, false);
    let found = open.releases(&registry.address, "dates").expect("an answer").expect("a package");
    let sum = &found[0].checksum;
    assert!(open.archive(&registry.address, "dates", "1.0.0", sum).is_ok());
    registry.spoil("dates", "1.0.0");
    let spoiled = told(&open.archive(&registry.address, "dates", "1.0.0", sum).expect_err("another"));
    assert!(spoiled.starts_with("dep::checksum: the archive of `dates` 1.0.0 from"), "{spoiled}");
    assert!(spoiled.contains(&format!("\n  expected {sum}\n  received sha256:")), "{spoiled}");
    let gone = told(&open.archive(&registry.address, "dates", "2.0.0", sum).expect_err("none"));
    assert!(gone.starts_with("dep::not-found: "), "{gone}");
}

#[test]
fn an_answer_that_is_not_of_a_registry_says_so() {
    let folder = Folder::new(&[]);
    let mut open = registries(&folder, false);
    let mut asked = |address: &str| told(&open.releases(address, "dates").expect_err("no registry"));
    for body in
        ["", "{}", "{\"name\":\"other\",\"versions\":[]}", "{\"name\":\"dates\",\"versions\":[{\"version\":\"1\"}]}"]
    {
        let address = serve(move |_| (200, Vec::new(), body.as_bytes().to_vec()));
        assert!(asked(&address).contains("is not what a registry says"), "{body}");
    }
    let busy = serve(|_| (503, Vec::new(), Vec::new()));
    assert!(asked(&busy).contains("it answers with the status 503"));
    assert!(asked("registry.example").contains("not an address that starts with https://"));
}

#[test]
fn a_registry_gives_its_advisories() {
    let (folder, registry) = (Folder::new(&[]), Registry::new());
    let one =
        r#"{"id":"A-1","package":"dates","affected":"<2","fixed":"2.0.0","severity":"high","description":"Bad."}"#;
    let two = r#"{"id":"A-2","package":"dates","affected":"*","severity":"low","description":"Odd."}"#;
    registry.warn(&format!("{one},{two}"));
    let found = registries(&folder, false).advisories(&registry.address).expect("the advisories");
    assert_eq!((found[0].severity, found[0].fixed.clone()), (Severity::High, Some(Version::new([2, 0, 0]))));
    assert_eq!((found[1].severity, found[1].fixed.clone()), (Severity::Low, None));
    assert_eq!(registries(&folder, true).advisories(&registry.address).expect("the cache"), found);
    registry.warn(r#"{"id":"A-3"}"#);
    assert!(registries(&folder, false).advisories(&registry.address).is_err());
    let none = serve(|_| (404, Vec::new(), Vec::new()));
    assert_eq!(registries(&folder, false).advisories(&none).expect("none"), []);
    assert!(Severity::ALL.into_iter().all(|one| Severity::from_name(one.name()) == Some(one)));
    assert!(Severity::from_name("x").is_none() && Severity::Low < Severity::Critical);
}

const CODE: Compiled<'_> =
    Compiled { name: "@acme/dates", version: "1.0.0", source: "sha256:00", target: "linux-arm64", toolchain: "1.0.0" };

// covers 018/FR-007
#[test]
fn a_registry_gives_the_compiled_code_of_a_version() {
    let (folder, registry) = (Folder::new(&[]), Registry::new());
    let kept = files(&[("v1/obj/a.o", "code")]);
    registry.compile(&CODE, &kept);
    let mut open = registries(&folder, false);
    assert_eq!(open.compiled(&registry.address, &CODE).expect("the code"), Some(kept));
    let path = "/api/v1/packages/acme/dates/1.0.0/ir/linux-arm64?toolchain=1.0.0";
    assert_eq!(registry.asked(), [path, "/.well-known/rt-registry-keys"]);
    let other = Compiled { toolchain: "1.0.1", ..CODE };
    assert_eq!(open.compiled(&registry.address, &other).expect("an answer"), None);
    assert_eq!(registries(&folder, true).compiled(&registry.address, &CODE).expect("nothing"), None);
}

// covers 018/FR-007
#[test]
fn compiled_code_that_the_registry_did_not_sign_is_refused() {
    let (folder, registry) = (Folder::new(&[]), Registry::new());
    registry.compile(&CODE, &files(&[("v1/obj/a.o", "code")]));
    let mut open = registries(&folder, false);
    let from_another = Compiled { source: "sha256:01", ..CODE };
    let refused = told(&open.compiled(&registry.address, &from_another).expect_err("of another source"));
    let start = format!("dep::signature: `{}` did not sign the compiled code of `@acme/dates` 1.0.0", registry.address);
    assert!(refused.starts_with(&start) && refused.contains("is not of the key"), "{refused}");
    for (field, why) in [
        (String::new(), "it has no signature"),
        (format!("{SIGNATURE}: a b"), "not in its form"),
        (format!("{SIGNATURE}: a b c"), "not in its form"),
        (format!("{SIGNATURE}: ed25519:{:032} 2026-12-29T10:00:00Z AAAA", 0), "does not publish the key"),
    ] {
        let address = serve(move |asked| {
            let keys = b"{\"keys\":[]}".to_vec();
            let fields = if field.is_empty() { Vec::new() } else { vec![field.clone()] };
            (200, fields, if asked.line.contains("/ir/") { b"code".to_vec() } else { keys })
        });
        let refused = told(&open.compiled(&address, &CODE).expect_err("not signed"));
        assert!(refused.contains(why), "{refused}");
    }
}

#[test]
fn a_registry_finds_the_packages_that_fit_some_words() {
    let folder = Folder::new(&[]);
    let one =
        r#"{"name":"@acme/dates","description":"Dates & hours.","version":"2.0.0","published":"2026-12-29T10:00:00Z"}"#;
    let address = serve(move |asked| match asked.line.as_str() {
        "GET /api/v1/search?q=dates%20%26%20%C3%B1 HTTP/1.1" => {
            (200, Vec::new(), format!("{{\"total\":1,\"page\":1,\"packages\":[{one}]}}").into_bytes())
        }
        "GET /api/v1/search?q= HTTP/1.1" => (200, Vec::new(), br#"{"packages":[{"name":"a"}]}"#.to_vec()),
        _ => (404, Vec::new(), Vec::new()),
    });
    let found = registries(&folder, false).search(&address, "dates & ñ").expect("the packages");
    let wanted =
        Found { name: "@acme/dates".to_owned(), version: "2.0.0".to_owned(), description: "Dates & hours.".to_owned() };
    assert_eq!(found, [wanted]);
    for words in ["", "other"] {
        let wrong = told(&registries(&folder, false).search(&address, words).expect_err("no package"));
        assert!(wrong.ends_with("what it finds is not what a registry says"), "{wrong}");
    }
    let offline = told(&registries(&folder, true).search(&address, "dates").expect_err("no network"));
    assert!(offline.ends_with("needs the network, and `--offline` was given"), "{offline}");
}
