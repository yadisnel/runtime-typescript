//! Story 2 of 001: each fault of FR-008 makes `check-deps` fail with its own message, and a clean tree passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use xtask::check_deps::{Finding, check};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A throwaway repository under the system temporary directory, removed on drop.
struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("rt-check-deps-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let fixture = Fixture(root);
        fixture.write("Cargo.lock", "version = 4\n\n[[package]]\nname = \"rt-names\"\nversion = \"0.1.0\"\n");
        fixture.write("third-party/README.md", ORIGIN);
        fixture.write("crates/rt-names/Cargo.toml", "[package]\nname = \"rt-names\"\nlicense = \"MIT\"\n");
        fixture.write("crates/rt-names/src/lib.rs", "//! names\n#![forbid(unsafe_code)]\n");
        fixture
    }

    fn write(&self, path: &str, content: &str) {
        let full = self.0.join(path);
        fs::create_dir_all(full.parent().expect("parent")).expect("create dir");
        fs::write(full, content).expect("write");
    }

    fn root(&self) -> &Path {
        &self.0
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const ORIGIN: &str = "# Code of others\n\n## Imported code\n\n| Original | rt crate | License |\n| --- | --- | --- |\n\
| `hash` | `rt-hash` | MIT |\n| `regress` | `rt-regex` | MIT OR Apache-2.0 |\n\n## Inventory\n\n\
| Source file | Destination file | SHA-256 at copy | State | Changes |\n| --- | --- | --- | --- | --- |\n";

fn kinds(findings: &[Finding]) -> Vec<&'static str> {
    findings.iter().map(Finding::kind).collect()
}

#[test]
fn a_clean_tree_passes() {
    let fixture = Fixture::new();
    assert_eq!(check(fixture.root()).expect("check runs"), Vec::new());
}

#[test]
fn a_foreign_package_in_the_lock_fails() {
    let fixture = Fixture::new();
    fixture.write(
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n\
         source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    );
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["foreign-package"]);
    assert!(findings[0].to_string().contains("serde"));
}

#[test]
fn a_system_test_that_no_manifest_declares_fails() {
    let fixture = Fixture::new();
    let test = "#[test]\nfn runs() {}\n";
    let manifest = "[package]\nname = \"rt-e2e\"\nautotests = false\n\n\
                    [[test]]\nname = \"a\"\npath = \"tests/a.rs\"\n";
    fixture.write("e2e/Cargo.toml", manifest);
    fixture.write("e2e/src/lib.rs", test);
    fixture.write("e2e/tests/a.rs", test);
    fixture.write("e2e/tests/common/mod.rs", "pub fn shared() {}\n");
    assert_eq!(check(fixture.root()).expect("check runs"), Vec::new());
    fixture.write("e2e/tests/b.rs", test);
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["undeclared-test"]);
    assert!(findings[0].to_string().starts_with("e2e/tests/b.rs: "), "{}", findings[0]);
}

/// The applications that rt is compared with (057 FR-002) have packages of the registry, in lock files of their own.
#[test]
fn the_applications_of_the_benchmarks_are_out_of_the_workspace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| fs::read_to_string(root.join(path)).expect(path);
    let fixture = Fixture::new();
    for name in ["axum", "reqwest"] {
        let folder = format!("bench/apps/{name}");
        assert!(read("Cargo.toml").contains(&format!("\"{folder}\"")), "{folder} is in `exclude`");
        for file in ["Cargo.toml", "Cargo.lock", "src/main.rs"] {
            let path = format!("{folder}/{file}");
            fixture.write(&path, &read(&path));
        }
        assert!(read(&format!("{folder}/Cargo.lock")).contains("registry+https"));
    }
    for path in ["node/package.json", "node/package-lock.json", "node/server.mjs", "bun/server.ts"] {
        let path = format!("bench/apps/{path}");
        fixture.write(&path, &read(&path));
    }
    assert_eq!(check(fixture.root()).expect("check runs"), Vec::new());
    assert!(!read("Cargo.lock").contains("registry+"));
}

#[test]
fn a_file_of_an_imported_crate_without_an_origin_row_fails() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-hash/Cargo.toml", "[package]\nname = \"rt-hash\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-hash/src/lib.rs", "//! hash\n#![forbid(unsafe_code)]\n");
    fixture.write("crates/rt-hash/LICENSE", "MIT\n");
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["missing-origin-row"; 3]);
}

#[test]
fn a_kept_file_that_changed_fails() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-hash/Cargo.toml", "[package]\nname = \"rt-hash\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-hash/src/lib.rs", "//! changed\n#![forbid(unsafe_code)]\n");
    fixture.write("crates/rt-hash/LICENSE", "MIT\n");
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let origin = format!(
        "{ORIGIN}| `src/lib.rs` | `crates/rt-hash/src/lib.rs` | `{empty}` | kept | |\n\
         | `Cargo.toml` | `crates/rt-hash/Cargo.toml` | `{empty}` | adapted | rename |\n\
         | `LICENSE` | `crates/rt-hash/LICENSE` | `{empty}` | adapted | rename |\n"
    );
    fixture.write("third-party/README.md", &origin);
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["changed-kept-file"]);
}

#[test]
fn a_gpl_license_and_missing_license_files_fail() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-regex/Cargo.toml", "[package]\nname = \"rt-regex\"\nlicense = \"GPL-3.0-only\"\n");
    let mut origin = ORIGIN.to_owned();
    origin.push_str("| `Cargo.toml` | `crates/rt-regex/Cargo.toml` | `00` | adapted | rename |\n");
    fixture.write("third-party/README.md", &origin);
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["license-not-allowed", "missing-license-file"]);
}

#[test]
fn an_apache_import_needs_a_notice() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-regex/Cargo.toml", "[package]\nname = \"rt-regex\"\nlicense = \"MIT OR Apache-2.0\"\n");
    fixture.write("crates/rt-regex/LICENSE-MIT", "MIT\n");
    let mut origin = ORIGIN.to_owned();
    origin.push_str("| `Cargo.toml` | `crates/rt-regex/Cargo.toml` | `00` | adapted | rename |\n");
    origin.push_str("| `LICENSE-MIT` | `crates/rt-regex/LICENSE-MIT` | `00` | adapted | none |\n");
    fixture.write("third-party/README.md", &origin);
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["missing-notice"]);
}

#[test]
fn the_engine_with_a_dependency_fails() {
    let fixture = Fixture::new();
    fixture.write(
        "crates/rt-engine/Cargo.toml",
        "[package]\nname = \"rt-engine\"\nlicense = \"Apache-2.0\"\n\n[dependencies]\nrt-names = { path = \"../rt-names\" }\n",
    );
    let findings = check(fixture.root()).expect("check runs");
    assert!(kinds(&findings).contains(&"engine-dependency"), "{findings:?}");
}

#[test]
fn std_fs_in_a_crate_without_io_fails() {
    let fixture = Fixture::new();
    fixture.write(
        "crates/rt-names/Cargo.toml",
        "[package]\nname = \"rt-names\"\nlicense = \"MIT\"\n\n[package.metadata.rt]\nio = false\n",
    );
    fixture.write("crates/rt-names/src/lib.rs", "//! names\n#![forbid(unsafe_code)]\nuse std::fs::read;\n");
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["io-in-pure-crate"]);
    assert!(findings[0].to_string().contains("std::fs"));
}

#[test]
fn a_path_that_only_contains_the_letters_of_std_fs_passes() {
    let fixture = Fixture::new();
    fixture.write(
        "crates/rt-names/Cargo.toml",
        "[package]\nname = \"rt-names\"\nlicense = \"MIT\"\n\n[package.metadata.rt]\nio = false\n",
    );
    let source = "//! names\n#![forbid(unsafe_code)]\nuse crate::zstd::fse::Table;\nuse crate::std::fs_table;\n";
    fixture.write("crates/rt-names/src/lib.rs", source);
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), Vec::<&str>::new());
}

#[test]
fn only_the_require_of_commonjs_refers_to_npm() {
    let fixture = Fixture::new();
    fixture.write("std/a.ts", "interface Auth { require(): User }\nexport const id = ctx.auth.require().id;\n");
    fixture.write("std/b.ts", "const fs = require(name);\n");
    let findings = check(fixture.root()).expect("findings");
    assert_eq!(kinds(&findings), ["npm-reference"]);
    assert!(findings[0].to_string().starts_with("std/b.ts"), "{}", findings[0]);
}

#[test]
fn the_extension_of_vscode_loads_the_editor_and_node_only() {
    let fixture = Fixture::new();
    fixture.write("editors/vscode/package.json", "{\"name\": \"rt\"}\n");
    let script = "require(\"vscode\"); require(\"node:path\"); require(\"./client.js\");\n";
    fixture.write("editors/vscode/extension.js", script);
    assert_eq!(kinds(&check(fixture.root()).expect("findings")), Vec::<&str>::new());
    fixture.write("editors/vscode/package.json", "{\"dependencies\": {}}\n");
    fixture.write("editors/vscode/extension.js", "require(\"vscode-languageclient\");\n");
    assert_eq!(kinds(&check(fixture.root()).expect("findings")), ["npm-reference", "npm-reference"]);
}

#[test]
fn npm_references_on_product_paths_fail() {
    let fixture = Fixture::new();
    fixture.write("examples/hello/package.json", "{}\n");
    fixture.write("std/lang/bad.ts", "const x = require(\"left-pad\");\n");
    fixture.write("crates/xtask/tests/fixtures/package.json", "{}\n");
    fixture.write("crates/rtc-swc/tests/found/typescript/a.ts", "const x = require(\"y\");\n");
    fixture.write("docs/npm.md", "npm does not exist in rt; package.json is not read.\n");
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["npm-reference", "npm-reference"]);
}

#[test]
fn a_crate_that_does_not_forbid_unsafe_fails_unless_the_list_allows_it() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-names/src/main.rs", "fn main() {}\n");
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["unsafe-not-forbidden"]);
    fixture.write("crates/rt-gc/Cargo.toml", "[package]\nname = \"rt-gc\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-gc/src/lib.rs", "//! collector\n");
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["unsafe-not-forbidden"]);
}

#[test]
fn each_file_with_unsafe_has_its_row() {
    let fixture = Fixture::new();
    let krate = "crates/rt-export-syn";
    fixture.write(&format!("{krate}/Cargo.toml"), "[package]\nname = \"rt-export-syn\"\nlicense = \"MIT\"\n");
    fixture.write(&format!("{krate}/src/lib.rs"), "//! syntax\n#![deny(unsafe_code)]\n");
    for file in ["syn/buffer.rs", "syn/token.rs", "unicode_ident/mod.rs"] {
        fixture.write(&format!("{krate}/src/{file}"), "#![expect(unsafe_code)]\n");
    }
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), Vec::<&str>::new());
    // Another file of the same folders has no permission.
    fixture.write(&format!("{krate}/src/syn/expr.rs"), "#![expect(unsafe_code)]\n");
    fixture.write(&format!("{krate}/src/unicode_ident/tables.rs"), "#[allow(unsafe_code)]\n");
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["unsafe-not-forbidden", "unsafe-not-forbidden"]);
    assert!(findings[0].to_string().starts_with("crates/rt-export-syn/src/syn/expr.rs"), "{}", findings[0]);
}

#[test]
fn what_builds_native_crates_is_in_no_other_crate() {
    let fixture = Fixture::new();
    let package = |name: &str, needs: &str| {
        format!("[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\ndependencies = [\n \"{needs}\",\n]\n\n")
    };
    let right = package("rt", "rt-export") + &package("rt-export", "rt-export-syn") + &package("rt-gc", "rt-exported");
    fixture.write("Cargo.lock", &format!("version = 4\n\n{right}"));
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), Vec::<&str>::new());
    let wrong = package("rt-runtime", "rt") + &package("rtc-ffi", "rt-export-syn 0.1.0");
    fixture.write("Cargo.lock", &format!("version = 4\n\n{right}{wrong}"));
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["native-only-dependency", "native-only-dependency"]);
    assert!(findings[1].to_string().contains("`rtc-ffi` depends on `rt-export-syn`"), "{}", findings[1]);

    // The attribute is a procedural macro: as a library, its code would be in the programs.
    fixture.write("Cargo.lock", "version = 4\n");
    let manifest = "[package]\nname = \"rt-export\"\nlicense = \"MIT\"\n\n[lib]\n";
    fixture.write("crates/rt-export/src/lib.rs", "//! macro\n#![forbid(unsafe_code)]\n");
    fixture.write("crates/rt-export/Cargo.toml", manifest);
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["macro-is-linked"]);
    fixture.write("crates/rt-export/Cargo.toml", &format!("{manifest}proc-macro = true\n"));
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), Vec::<&str>::new());
}

#[test]
fn a_folder_row_covers_its_files_and_checks_their_tree() {
    let fixture = Fixture::new();
    fixture.write("crates/rt-hash/Cargo.toml", "[package]\nname = \"rt-hash\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-hash/src/lib.rs", "//! hash\n#![forbid(unsafe_code)]\n");
    fixture.write("crates/rt-hash/LICENSE", "MIT\n");
    fixture.write("crates/rt-hash/tests/fixtures/a.ts", "let a = 1;\n");
    fixture.write("crates/rt-hash/tests/fixtures/sub/b.ts", "let b = 2;\n");
    let tree = xtask::origin_doc::tree_sha256(&fixture.root().join("crates/rt-hash/tests/fixtures")).expect("hash");
    let origin = format!(
        "{ORIGIN}| — | `crates/rt-hash/Cargo.toml` | — | new | |\n| — | `crates/rt-hash/src/lib.rs` | — | new | |\n\
         | — | `crates/rt-hash/LICENSE` | — | new | |\n\
         | `tests/` | `crates/rt-hash/tests/fixtures/` | `{tree}` | kept | |\n"
    );
    fixture.write("third-party/README.md", &origin);
    assert_eq!(check(fixture.root()).expect("check runs"), Vec::new());

    fixture.write("crates/rt-hash/tests/fixtures/sub/b.ts", "let b = 3;\n");
    let findings = check(fixture.root()).expect("check runs");
    assert_eq!(kinds(&findings), ["changed-kept-file"]);
    assert!(findings[0].to_string().contains("crates/rt-hash/tests/fixtures/"));

    fixture.write("crates/rt-hash/tests/other.rs", "\n");
    assert!(kinds(&check(fixture.root()).expect("check runs")).contains(&"missing-origin-row"));
}

#[test]
fn the_tree_hash_lists_relative_paths_in_order() {
    let fixture = Fixture::new();
    fixture.write("tree/z.txt", "z");
    fixture.write("tree/a/b.txt", "b");
    let line = |path: &str, text: &str| format!("{path}\t{}\n", xtask::sha256::hex(text.as_bytes()));
    let expected = xtask::sha256::hex(format!("{}{}", line("a/b.txt", "b"), line("z.txt", "z")).as_bytes());
    assert_eq!(xtask::origin_doc::tree_sha256(&fixture.root().join("tree")).expect("hash"), expected);
}

#[test]
fn a_crate_with_an_unsafe_module_holds_it_only_there() {
    let fixture = Fixture::new();
    let origin = format!("{ORIGIN}| — | `crates/rt-hash/` | — | new | |\n");
    fixture.write("third-party/README.md", &origin);
    fixture.write("crates/rt-hash/Cargo.toml", "[package]\nname = \"rt-hash\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-hash/LICENSE", "MIT\n");
    fixture.write("crates/rt-hash/src/lib.rs", "//! hash\n#![deny(unsafe_code)]\nmod arch;\nmod sha1;\n");
    fixture.write("crates/rt-hash/src/arch/mod.rs", "#![expect(unsafe_code, reason = \"core::arch\")]\n");
    fixture.write("crates/rt-hash/src/sha1.rs", "//! portable\n");
    assert_eq!(check(fixture.root()).expect("check runs"), []);

    for attribute in ["#![allow(unsafe_code)]\n", "#[expect(unsafe_code, reason = \"fast\")]\nfn f() {}\n"] {
        fixture.write("crates/rt-hash/src/sha1.rs", attribute);
        let findings = check(fixture.root()).expect("check runs");
        assert_eq!(kinds(&findings), ["unsafe-not-forbidden"]);
        assert!(findings[0].to_string().contains("crates/rt-hash/src/sha1.rs"));
    }

    fixture.write("crates/rt-hash/src/sha1.rs", "//! portable\n");
    fixture.write("crates/rt-hash/src/lib.rs", "//! hash\nmod arch;\n");
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["unsafe-not-forbidden"]);
}

#[test]
fn a_crate_with_an_unsafe_file_holds_it_only_there() {
    let fixture = Fixture::new();
    let origin = format!("{ORIGIN}| — | `crates/rt-random/` | — | new | |\n");
    fixture.write("third-party/README.md", &origin);
    fixture.write("crates/rt-random/Cargo.toml", "[package]\nname = \"rt-random\"\nlicense = \"MIT\"\n");
    fixture.write("crates/rt-random/src/lib.rs", "//! random\n#![deny(unsafe_code)]\nmod sys;\n");
    fixture.write("crates/rt-random/src/sys.rs", "#![expect(unsafe_code, reason = \"getrandom\")]\n");
    assert_eq!(check(fixture.root()).expect("check runs"), []);

    fixture.write("crates/rt-random/src/sys_other.rs", "#![allow(unsafe_code)]\n");
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["unsafe-not-forbidden"]);
}

#[test]
fn a_member_called_require_is_no_npm_reference() {
    let fixture = Fixture::new();
    let members = [
        "interface Env { require(name: string): string; }",
        "interface Guard<C, U> { require(ctx?: C): U; require(): U; }",
        "const port = env.require(\"PORT\");",
        "const own = env?.require(name);",
        "mustrequire(\"PORT\");",
    ];
    fixture.write("std/config/mod.ts", &members.join("\n"));
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), Vec::<&str>::new());
    for (index, call) in
        ["require(name)", "f(require(\"y\"))", "module.require(\"y\")", "...require('y')", "a ? require(b) : c"]
            .iter()
            .enumerate()
    {
        fixture.write(&format!("std/bad/{index}.js"), call);
    }
    assert_eq!(kinds(&check(fixture.root()).expect("check runs")), ["npm-reference"; 5]);
}
