//! Each command of the dependencies with the installed `rt`, one after another in the same project, against a registry
//! of this machine.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done};
use rt_pkg_test::{Folder, Registry, VERIFIED, manifest};

const MAIN: &str = "import { version } from \"dates\";\n\nconsole.log(version);\n";
const CRATE: &str =
    "[package]\nname = \"words\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrt = \"0.1\"\n";
const EXPORTS: &str = "#[rt::export]\npub fn twice(n: u32) -> u32 {\n    n * 2\n}\n";
const ADVISORY: &str = "{\"id\":\"RT-1\",\"package\":\"dates\",\"affected\":\"<2.2.0\",\"fixed\":\"2.2.0\",\
    \"severity\":\"high\",\"description\":\"It reads a date twice.\"}";

struct Shop {
    toolchain: Toolchain,
    folder: Folder,
    registry: Registry,
}

/// The exit code of a command, what it writes and what it says of its work.
type Ran = (Option<i32>, String, String);

impl Shop {
    fn new(name: &str) -> Self {
        let registry = Registry::new();
        registry.publish("zones", "1.2.0", "");
        registry.publish("dates", "2.0.0", "");
        registry.publish("dates", "2.1.0", "zones = \"^1\"");
        let place = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let text = manifest("shop", "1.0.0", "") + &registry.table();
        let folder = Folder::new(&[("app/rt.toml", &text), ("app/src/main.ts", MAIN)]);
        Self { toolchain: Toolchain::install(&place.join(name)), folder, registry }
    }

    fn rt(&self, line: &str) -> Command {
        let mut command = self.toolchain.rt();
        command.env("XDG_CACHE_HOME", self.folder.0.join("cache"));
        command.args(line.split_whitespace()).current_dir(self.folder.0.join("app"));
        command
    }

    fn ran(&self, line: &str) -> Ran {
        let output = self.rt(line).output().expect("rt runs");
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
        (output.status.code(), text(output.stdout), text(output.stderr))
    }

    /// What a command that ends well writes and says.
    fn well(&self, line: &str) -> String {
        let (code, out, err) = self.ran(line);
        assert_eq!(code, Some(0), "rt {line}: {out}{err}");
        out + &err
    }

    fn read(&self, path: &str) -> String {
        self.folder.read(&format!("app/{path}"))
    }

    /// What the program prints once it is built.
    fn printed(&self) -> String {
        self.well("build");
        let program: PathBuf = self.folder.0.join("app/dist/shop");
        // The modules of a program run in each of its cores.
        String::from_utf8(done(Command::new(program).env("RT_CORES", "1")).stdout).expect("UTF-8")
    }
}

#[test]
fn a_package_of_the_registry_goes_through_every_command() {
    let shop = Shop::new("dependencies");
    let (code, _, err) = shop.ran("build");
    assert!(code == Some(1) && err.contains("module::not-declared"), "{err}");
    let said = shop.well("add dates@2");
    assert!(said.contains("added dates 2.1.0") && said.contains("added zones 1.2.0"), "{said}");
    assert_eq!(shop.printed(), "2.1.0\n");

    let tree = shop.well("tree");
    assert!(tree.contains("── dates 2.1.0") && tree.contains("── zones 1.2.0"), "{tree}");
    assert!(!shop.well("tree --depth 1").contains("zones"));
    let users = shop.well("tree --invert zones");
    assert!(
        users.starts_with("zones 1.2.0") && users.contains("dates 2.1.0") && users.contains("shop 1.0.0"),
        "{users}"
    );

    shop.registry.publish("dates", "2.2.0", "");
    shop.registry.publish("dates", "3.0.0", "");
    shop.registry.warn(ADVISORY);
    let (code, out, _) = shop.ran("audit");
    assert!(code == Some(1) && out.contains("RT-1 high: `dates` 2.1.0") && out.contains("corrected in 2.2.0"), "{out}");
    let outdated = shop.well("outdated --json");
    assert!(outdated.contains("\"locked\":\"2.1.0\",\"compatible\":\"2.2.0\",\"latest\":\"3.0.0\""), "{outdated}");
    assert!(shop.well("update dates --precise 2.0.0").contains("dates 2.1.0 → 2.0.0"));
    assert_eq!(shop.printed(), "2.0.0\n");
    assert!(shop.well("update").contains("dates 2.0.0 → 2.2.0"));
    assert_eq!(shop.printed(), "2.2.0\n");
    assert!(shop.well("audit").contains("0 advisories"));
    assert!(shop.well("audit --provenance").contains("unverified  dates 2.2.0"));

    shop.well("vendor");
    assert!(shop.read("vendor/dates/src/mod.ts").contains("2.2.0"));
    assert!(shop.read("rt.toml").contains("vendor = \"vendor\""));
    let (code, _, err) = shop.ran("remove nothing");
    assert!(code == Some(2) && err.contains("no dependency `nothing`"), "{err}");
    shop.well("remove dates");
    assert!(!shop.read("rt.toml").contains("dates") && !shop.read("rt.lock").contains("dates"));
    assert!(shop.ran("check").2.contains("module::not-declared"));
}

#[test]
fn a_package_comes_from_each_place_that_add_takes() {
    let shop = Shop::new("dependency-places");
    let other = Registry::new();
    other.publish_with("@acme/words", "1.0.0", "", VERIFIED);
    let table = format!("acme = \"{}\"\n", other.address);
    shop.folder.write("app/rt.toml", &(shop.read("rt.toml") + &table));
    for (folder, name) in [("own", "own"), ("remote", "remote")] {
        shop.folder.write(&format!("{folder}/rt.toml"), &manifest(name, "0.1.0", ""));
        shop.folder.write(&format!("{folder}/src/mod.ts"), &format!("export const {name} = \"{name}\";\n"));
    }
    shop.folder.commit("remote");
    shop.folder.git("remote", &["tag", "v0.1.0"]);
    shop.folder.write("app/native/words/Cargo.toml", CRATE);
    shop.folder.write("app/native/words/src/lib.rs", EXPORTS);

    shop.well("add dates --dev");
    shop.well("add dates");
    shop.well("add @acme/words --registry acme");
    shop.well("add --path ../own");
    shop.well(&format!("add --git file://{} --tag v0.1.0", shop.folder.0.join("remote").display()));
    shop.well("add words --crate --path native/words");
    let text = shop.read("rt.toml");
    for part in ["registry = \"acme\"", "path = \"../own\"", "tag = \"v0.1.0\"", "[crates]"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    shop.folder.write(
        "app/src/main.ts",
        "import { version } from \"@acme/words\";\nimport { twice } from \"crate:words\";\nimport { own } from \"own\";\n\
         import { remote } from \"remote\";\n\nconsole.log(version, own, remote, twice(4));\n",
    );
    assert_eq!(shop.printed(), "1.0.0 own remote 8\n");
    assert!(shop.well("audit --provenance").contains("verified    @acme/words 1.0.0"));
    let (code, _, err) = shop.ran("add express");
    assert!(code != Some(0) && err.contains("dep::npm"), "{err}");
}

/// Changes something of the registry and says what `rt add` answers.
fn refused(shop: &Shop, change: impl FnOnce(&Registry)) -> String {
    change(&shop.registry);
    let before = shop.read("rt.toml");
    let (code, out, err) = shop.ran("add dates");
    assert_eq!(code, Some(1), "{out}{err}");
    assert_eq!(shop.read("rt.toml"), before, "the manifest stays as it was");
    err
}

#[test]
fn a_package_that_somebody_changed_is_not_added() {
    let shop = Shop::new("dependency-changes");
    let said = refused(&shop, |registry| registry.tamper("dates", "2.1.0", "\"unverified\"", "\"verified\""));
    assert!(said.contains("error[dep::signature]"), "a changed statement: {said}");
    shop.registry.publish("dates", "2.1.0", "");
    let said = refused(&shop, |registry| registry.sign_again("dates", "2.1.0", 9, false));
    assert!(said.contains("error[dep::signature]"), "a key that the registry does not have: {said}");
    shop.registry.publish("dates", "2.1.0", "");
    // The registry has another archive, and says the checksum of that one.
    let said = refused(&shop, |registry| {
        registry.spoil("dates", "2.1.0");
        registry.tamper("dates", "2.1.0", "\"checksum\":\"sha256:", "\"checksum\":\"sha256:0");
    });
    assert!(said.contains("error[dep::signature]"), "another archive with its checksum: {said}");
    shop.registry.publish("dates", "2.1.0", "");
    let said = refused(&shop, |registry| registry.spoil("dates", "2.1.0"));
    assert!(said.contains("error[dep::checksum]"), "a changed archive: {said}");
    shop.registry.publish("dates", "2.1.0", "");
    shop.well("add dates");
}
