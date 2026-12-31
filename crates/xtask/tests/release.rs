//! The archives of the toolchain and their publication, with programs of the test in place of cargo, Vault and GitHub.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use rt_crypto::curve25519::{Ed25519KeyPair, ed25519_verify};
use rt_json_core::{Value, parse};
use rt_names::{LINUX_ARM64, LINUX_X64, TARGETS, Target};
use rt_pkg::archive::Files;
use rt_pkg::release::{Key, MANIFEST, Manifest, SIGNATURE, archive_name, keys_of, pack};
use xtask::gates::{Shell, Step};
use xtask::release::{Plan, Publisher, base64, bill, installer, prepare, provenance, publish};
use xtask::sign::{Vault, create};
use xtask::temp::TempDir;
use xtask::toolchain::{Place, build, collect, steps};

const SEED: [u8; 32] = [9; 32];
const DAY: &str = "2026-12-29";

fn key(name: &str, (from, until): (&str, &str)) -> Key {
    let public = Ed25519KeyPair::from_seed(&SEED).public_key();
    Key { name: name.to_owned(), public, from: from.to_owned(), until: until.to_owned() }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, text).expect("the file");
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A program of the shell with this text.
fn program(root: &Path, name: &str, text: &str) -> String {
    write(root, name, &format!("#!/bin/sh\n{text}\n"));
    let path = root.join(name);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("the permissions");
    path.display().to_string()
}

/// A repository with one file of each kind that an archive has, and the place where its parts are built.
fn place(root: &Path) -> Place {
    for (path, text) in [
        ("LICENSE", "MIT"),
        ("llvm/bin/llvm-profdata", "the tool"),
        ("Cargo.toml", "[workspace.package]\nlicense = \"MIT\"\n"),
        ("std/http/mod.ts", "export {};\n"),
        ("std/CLAUDE.md", "notes"),
        ("std/.rt/types.d.ts", "x"),
        ("toolchain/debug/rt_gdb.py", "pass\n"),
        ("crates/rt-native/Cargo.toml", "[package]\nname = \"rt\"\nlicense.workspace = true\n"),
        ("crates/rt-native/toolchain.toml", "[workspace]\n"),
        ("crates/rt-export/Cargo.toml", "[package]\nname = \"rt-export\"\nlicense.workspace = true\n"),
        ("crates/rt-export/src/lib.rs", "the attribute"),
        ("crates/rt-export-syn/Cargo.toml", "[package]\nname = \"rt-export-syn\"\nlicense = \"MIT\"\n"),
        ("crates/rt-one/Cargo.toml", "[package]\nname = \"rt-one\"\nlicense.workspace = true\n"),
        ("crates/rt-one/NOTICE", "a notice"),
        ("crates/rt-one/src/LICENSE.rs", "code"),
        ("crates/rt-two/Cargo.toml", "[package]\nname = \"rt-two\"\nlicense = \"Apache-2.0\"\n"),
        ("crates/rtc-link/licenses/musl.txt", "the license of musl"),
        ("third-party/files.md", "### `crates/rt-two` from `other` at `abc123`\n"),
        ("scripts/install.sh", "#!/bin/sh\nKEYS='@KEYS@'\n"),
    ] {
        write(root, path, text);
    }
    Place {
        root: root.to_path_buf(),
        target: root.join("target/toolchain"),
        sysroot: root.join("rust"),
        cargo_home: root.join("cargo"),
        llvm: root.join("llvm"),
        commit: Some("0a1b".to_owned()),
    }
}

/// A shell that leaves the file that each build of cargo would leave.
struct Cargo<'a> {
    place: &'a Place,
    lines: Vec<String>,
}

impl Shell for Cargo<'_> {
    fn run(&mut self, step: &Step) -> Result<bool, String> {
        self.lines.push(step.line());
        let after = |name: &str| step.args.iter().skip_while(|arg| *arg != name).nth(1).cloned();
        let triple = after("--target").expect("a target");
        let folder = self.place.target.join(&triple);
        match after("--package").as_deref() {
            Some("rt-cli") => write(&folder, "toolchain/rt", "the program"),
            Some("rt-start") => {
                write(&folder, "release/librt_start.a", &triple);
                write(&folder, "release/librt_runtime.bc", "bitcode");
                let profile = format!("lib/rustlib/{triple}/lib/libprofiler_builtins-0a.rlib");
                write(&self.place.sysroot, &profile, "profile");
            }
            _ => return Ok(false),
        }
        for target in TARGETS {
            for file in ["rcrt1.o", "crti.o", "crtn.o", "libc.a", "libunwind.a"] {
                let folder = format!("lib/rustlib/{}/lib/self-contained", target.musl_triple);
                write(&self.place.sysroot, &format!("{folder}/{file}"), file);
            }
        }
        Ok(true)
    }
}

/// A shell in which every step fails.
struct Broken;

impl Shell for Broken {
    fn run(&mut self, _: &Step) -> Result<bool, String> {
        Ok(false)
    }
}

#[test]
fn an_archive_has_the_program_of_its_host_and_the_runtime_of_every_target() {
    let folder = TempDir::new("toolchain").expect("a folder");
    let place = place(&folder);
    let mut cargo = Cargo { place: &place, lines: Vec::new() };
    let out = folder.join("out");
    let path = build(&mut cargo, &place, &out, ("0.2.0", DAY), LINUX_ARM64).expect("an archive");
    assert_eq!(path, out.join("rt-0.2.0-linux-arm64.tar.zst"));
    let manifest = Manifest::parse(&fs::read(out.join(MANIFEST)).expect("a manifest")).expect("a manifest");
    assert_eq!((manifest.version.as_str(), manifest.date.as_str(), manifest.key.as_str()), ("0.2.0", DAY, ""));
    let bytes = fs::read(&path).expect("the archive");
    let files = manifest.archive("linux-arm64").expect("the archive of the host").unpack(&bytes).expect("its files");
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    let runtimes = ["linux-arm64-gnu", "linux-arm64-musl", "linux-x64-gnu", "linux-x64-musl"];
    let runtimes = runtimes.iter().flat_map(|name| {
        ["librt_profile.a", "librt_runtime.a", "librt_runtime.bc"].map(|file| format!("lib/rt/{name}/{file}"))
    });
    let musl = ["linux-arm64", "linux-x64"].iter().flat_map(|target| {
        ["crti.o", "crtn.o", "libc.a", "libunwind.a", "rcrt1.o"].map(|file| format!("sysroot/musl-{target}/lib/{file}"))
    });
    let first = [
        "LICENSE",
        "bin/llvm-profdata",
        "bin/rt",
        "crates/Cargo.toml",
        "crates/rt-export-syn/Cargo.toml",
        "crates/rt-export/Cargo.toml",
        "crates/rt-export/src/lib.rs",
        "crates/rt-native/Cargo.toml",
        "crates/rt-native/toolchain.toml",
        "debug/rt_gdb.py",
    ]
    .map(str::to_owned);
    let licenses = ["licenses/rt-one/NOTICE", "licenses/rust/musl.txt"].map(str::to_owned);
    let last = ["std/http/mod.ts".to_owned()];
    let wanted: Vec<String> = first.into_iter().chain(runtimes).chain(licenses).chain(last).chain(musl).collect();
    assert_eq!(names, wanted);
    assert_eq!(files["lib/rt/linux-x64-gnu/librt_runtime.a"], b"x86_64-unknown-linux-gnu");
    assert_eq!(files["crates/Cargo.toml"], files["crates/rt-native/toolchain.toml"]);
    // Another build gives the same bytes.
    build(&mut cargo, &place, &out, ("0.2.0", DAY), LINUX_ARM64).expect("an archive");
    assert_eq!(fs::read(&path).expect("the archive"), bytes);
}

#[test]
fn the_builds_take_the_paths_of_the_machine_out() {
    let folder = TempDir::new("steps").expect("a folder");
    let place = place(&folder);
    let list = steps(&place, LINUX_X64);
    assert_eq!(list.len(), 5);
    let line = list[0].line();
    assert!(line.contains("--profile toolchain --package rt-cli --target x86_64-unknown-linux-musl"), "{line}");
    assert!(list[0].env.contains(&("RT_LLVM_DIR".to_owned(), place.llvm.display().to_string())));
    assert!(list[0].env.contains(&("RT_COMMIT".to_owned(), "0a1b".to_owned())));
    let line = list[1].line();
    assert!(line.contains("-- --emit=llvm-bc=") && line.ends_with("/release/librt_runtime.bc"), "{line}");
    for step in &list {
        let value = |name: &str| step.env.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
        let flags = value("CARGO_ENCODED_RUSTFLAGS").expect("the flags");
        let maps: Vec<&str> = flags.split('\x1f').map(|flag| flag.rsplit_once('=').expect("a map").1).collect();
        assert_eq!(maps, ["/rt", "/cargo", "/rust"]);
        assert_eq!(value("SOURCE_DATE_EPOCH"), Some("0"));
    }
}

#[test]
fn llvm_is_built_once() {
    let folder = TempDir::new("llvm").expect("a folder");
    let mut place = place(&folder);
    let there = steps(&place, LINUX_X64).len();
    place.llvm = folder.join("target/llvm/x64");
    let list = steps(&place, LINUX_X64);
    assert_eq!(list.len(), there + 1);
    assert_eq!(list[0].line(), format!("scripts/build-llvm.sh {} x86_64-linux-musl", place.llvm.display()));
}

#[test]
fn a_part_that_is_missing_stops_the_archive() {
    let folder = TempDir::new("missing").expect("a folder");
    let place = place(&folder);
    let why = collect(&place, LINUX_X64).expect_err("an error");
    assert!(why.contains("x86_64-unknown-linux-musl/toolchain/rt: "), "{why}");
    let why = build(&mut Broken, &place, &folder.join("out"), ("0.2.0", DAY), LINUX_X64).expect_err("an error");
    assert!(why.ends_with("` failed") && !folder.join("out").exists(), "{why}");
}

#[test]
fn base64_is_that_of_rfc_4648() {
    let vectors = ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"];
    for (length, wanted) in vectors.iter().enumerate() {
        assert_eq!(base64(&b"foobar"[..length]), *wanted);
    }
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
}

#[test]
fn the_installer_takes_the_keys_as_openssl_reads_them() {
    // The example of RFC 8410, section 10.1.
    let hex = "19bf44096984cdfe8541bac167dc3b96c85086aa30b6b6cb0c5c38ad703166e1";
    let keys = keys_of(&format!("one {hex} 2026-01-01 2026-12-31\ntwo {hex} 2027-01-01 2027-12-31")).expect("keys");
    let script = installer("a\nKEYS='@KEYS@'\n", &keys).expect("a script");
    let public = "MCowBQYDK2VwAyEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=";
    let lines = format!("one 2026-01-01 2026-12-31 {public}\ntwo 2027-01-01 2027-12-31 {public}");
    assert_eq!(script, format!("a\nKEYS='{lines}'\n"));
    assert_eq!(installer("a", &keys), Err("scripts/install.sh has not one `@KEYS@`".to_owned()));
    let own = fs::read_to_string(repository().join("scripts/install.sh")).expect("the script");
    assert!(installer(&own, &keys).is_ok());
}

/// Writes in `<folder>/<host>/` the archive that `cargo xtask toolchain` would leave.
fn built(folder: &Path, target: Target, version: &str, date: &str) {
    let files = Files::from([("bin/rt".to_owned(), target.name.as_bytes().to_vec())]);
    let (bytes, archive) = pack(&archive_name(version, target.name), &files).expect("an archive");
    let folder = folder.join(target.name);
    fs::create_dir_all(&folder).expect("the folder");
    fs::write(folder.join(&archive.name), bytes).expect("the archive");
    let text = str::to_owned;
    let manifest = Manifest { version: text(version), date: text(date), key: String::new(), archives: vec![archive] };
    fs::write(folder.join(MANIFEST), manifest.text()).expect("the manifest");
}

/// A Vault that keeps the secrets in a folder.
fn vault(root: &Path) -> Vault {
    let kept = root.join("secret").display().to_string();
    let text = format!(
        "case \"$2\" in\n  get) [ \"$3 $4\" = '-field=seed kv/rt' ] && cat '{kept}' ;;\n  put) [ \"$3 $4 $5\" = \
         '-cas=0 kv/rt seed=-' ] && [ ! -e '{kept}' ] && cat > '{kept}' ;;\nesac"
    );
    Vault { program: program(root, "vault", &text), path: "kv/rt".to_owned() }
}

fn hex(bytes: &[u8]) -> String {
    rt_pkg::archive::hex(bytes)
}

/// The value of a field inside others.
fn at<'a>(value: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(value, |value, name| match name.parse::<usize>() {
        Ok(index) => &value.as_array().expect("a list")[index],
        Err(_) => value.get(name).unwrap_or_else(|| panic!("no `{name}` in {value:?}")),
    })
}

#[test]
fn a_release_is_signed_with_the_last_key_that_can() {
    let folder = TempDir::new("release").expect("a folder");
    place(&folder);
    let out = folder.join("dist");
    for target in TARGETS {
        built(&out, *target, "0.2.0", DAY);
    }
    write(&folder, "secret", &format!("{}\n", hex(&SEED)));
    let keys = [
        key("first", ("2026-01-01", "2027-12-31")),
        key("last", ("2026-12-01", "2028-12-31")),
        key("next", ("2028-01-01", "2030-12-31")),
    ];
    let plan = Plan { root: &folder, audits: &folder, folder: &out, version: "0.2.0", commit: "c0ffee", keys: &keys };
    let paths = prepare(&plan, &vault(&folder)).expect("a release");
    let names: Vec<String> =
        paths.iter().map(|path| path.file_name().expect("a name").to_string_lossy().into_owned()).collect();
    let wanted = [
        "rt-0.2.0-linux-x64.tar.zst",
        "rt-0.2.0-linux-arm64.tar.zst",
        MANIFEST,
        SIGNATURE,
        "install.sh",
        "rt-0.2.0.cdx.json",
        "rt-0.2.0.intoto.jsonl",
    ];
    assert_eq!(names, wanted);
    let read = |name: &str| fs::read(out.join(name)).expect("the file");
    let manifest = Manifest::verified(&read(MANIFEST), &read(SIGNATURE), &keys).expect("a signed manifest");
    assert_eq!((manifest.key.as_str(), manifest.archives.len()), ("last", 2));
    assert!(String::from_utf8(read("install.sh")).expect("a text").contains("last 2026-12-01 2028-12-31 MCow"));
    let envelope = parse(&read("rt-0.2.0.intoto.jsonl")).expect("JSON");
    assert_eq!(at(&envelope, &["signatures", "0", "keyid"]).as_str(), Some("last"));
    // Nothing that was written has the seed.
    for path in &paths {
        let bytes = fs::read(path).expect("the file");
        assert!(!bytes.windows(64).any(|part| part == hex(&SEED).as_bytes()), "{}", path.display());
    }
}

#[test]
fn a_release_with_something_wrong_is_not_signed() {
    let folder = TempDir::new("wrong").expect("a folder");
    place(&folder);
    let out = folder.join("dist");
    let vault = vault(&folder);
    let keys = [key("one", ("2026-01-01", "2026-12-31"))];
    let plan = Plan { root: &folder, audits: &folder, folder: &out, version: "0.2.0", commit: "c0ffee", keys: &keys };
    let why = |plan: &Plan<'_>| prepare(plan, &vault).expect_err("an error");
    assert!(why(&plan).contains("linux-x64/manifest.json: "));
    built(&out, LINUX_X64, "0.2.0", DAY);
    built(&out, LINUX_ARM64, "0.1.0", DAY);
    assert!(why(&plan).ends_with("linux-arm64 has no archive of 0.2.0"));
    built(&out, LINUX_ARM64, "0.2.0", "2026-12-30");
    assert_eq!(why(&plan), "the archives are of 2026-12-29 and 2026-12-30");
    built(&out, LINUX_ARM64, "0.2.0", DAY);
    let none = "no key of crates/rt-pkg/release-keys.txt signs releases of 2026-12-29";
    assert_eq!(why(&Plan { keys: &[], ..plan.clone() }), none);
    assert_eq!(why(&Plan { keys: &[key("old", ("2025-01-01", "2025-12-31"))], ..plan.clone() }), none);
    assert!(why(&plan).ends_with("gave no `seed` of `kv/rt`"));
    write(&folder, "secret", "not a seed");
    assert_eq!(why(&plan), "the field `seed` of `kv/rt` is not a seed of 32 bytes in hexadecimal");
    write(&folder, "secret", &hex(&[1; 32]));
    assert_eq!(why(&plan), "the signature of the manifest is wrong");
    write(&out, "linux-x64/rt-0.2.0-linux-x64.tar.zst", "x");
    assert!(why(&plan).contains("is not the file of the manifest"));
}

#[test]
fn the_statement_of_provenance_names_the_files_and_the_commit() {
    let key = key("one", ("2026-01-01", "2026-12-31"));
    let pair = Ed25519KeyPair::from_seed(&SEED);
    let here = Path::new(".");
    let plan = Plan { root: here, audits: here, folder: here, version: "0.2.0", commit: "c0ffee", keys: &[] };
    let text = provenance(&plan, &[("a.tar.zst".to_owned(), "ab".repeat(32))], (&key, &pair)).expect("a statement");
    let envelope = parse(text.as_bytes()).expect("JSON");
    assert_eq!(at(&envelope, &["payloadType"]).as_str(), Some("application/vnd.in-toto+json"));
    let body = unbase64(at(&envelope, &["payload"]).as_str().expect("a payload"));
    let signature = unbase64(at(&envelope, &["signatures", "0", "sig"]).as_str().expect("a signature"));
    let covered = [format!("DSSEv1 28 application/vnd.in-toto+json {} ", body.len()).as_bytes(), &body].concat();
    assert!(ed25519_verify(&pair.public_key(), &covered, &signature));
    let body = parse(&body).expect("JSON");
    assert_eq!(at(&body, &["subject", "0", "digest", "sha256"]).as_str(), Some("ab".repeat(32).as_str()));
    let source = at(&body, &["predicate", "buildDefinition", "resolvedDependencies", "0"]);
    assert_eq!(at(source, &["digest", "gitCommit"]).as_str(), Some("c0ffee"));
    let place = "git+https://github.com/yadisnel/runtime-typescript@refs/tags/v0.2.0";
    assert_eq!(at(source, &["uri"]).as_str(), Some(place));
}

fn unbase64(text: &str) -> Vec<u8> {
    const DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digits: Vec<u32> = text
        .trim_end_matches('=')
        .chars()
        .map(|c| u32::try_from(DIGITS.find(c).expect("a digit")).expect("6 bits"))
        .collect();
    let bytes = digits.chunks(4).flat_map(|chunk| {
        let all = chunk.iter().enumerate().fold(0, |all, (at, digit)| all | digit << (18 - 6 * at));
        let [_, one, two, three] = all.to_be_bytes();
        [one, two, three].into_iter().take(chunk.len() - 1)
    });
    bytes.collect()
}

#[test]
fn the_bill_has_every_crate_of_the_workspace_with_its_origin() {
    let text = bill(&repository(), "0.2.0").expect("a bill");
    let bill_of_all = parse(text.as_bytes()).expect("JSON");
    let list = at(&bill_of_all, &["components"]).as_array().expect("a list");
    let names: Vec<&str> = list.iter().map(|part| at(part, &["name"]).as_str().expect("a name")).collect();
    let folders = fs::read_dir(repository().join("crates")).expect("the crates").flatten();
    let folders: Vec<String> = folders
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(folders.len() > 80 && folders.iter().all(|name| names.contains(&name.as_str())), "{names:?}");
    let folder = TempDir::new("bill").expect("a folder");
    place(&folder);
    let small = parse(bill(&folder, "0.2.0").expect("a bill").as_bytes()).expect("JSON");
    let list = at(&small, &["components"]).as_array().expect("a list");
    assert_eq!(list.len(), 5, "the folder of licenses is not a crate");
    // After those that a Rust crate of a project uses.
    let list = &list[3..];
    let license = |at_: usize| at(&list[at_], &["licenses", "0", "expression"]).as_str();
    assert_eq!((license(0), license(1)), (Some("MIT"), Some("Apache-2.0")));
    assert_eq!(at(&list[1], &["pedigree", "ancestors", "0", "version"]).as_str(), Some("abc123"));
    // Once a crate links LLVM, the bill has it with its pinned source.
    write(&folder, "crates/rtc-codegen-llvm/Cargo.toml", "[package]\n");
    write(&folder, "scripts/fetch-pinned.sh", "  \"node|1|x86_64|cd|https://nodejs.org/\"\n");
    assert_eq!(bill(&folder, "0.2.0"), Err("scripts/fetch-pinned.sh has no `llvm-project`".to_owned()));
    write(&folder, "scripts/fetch-pinned.sh", "  \"llvm-project|22.1.8|x86_64|ab|https://github.com/llvm\"\n");
    let with = parse(bill(&folder, "0.2.0").expect("a bill").as_bytes()).expect("JSON");
    let llvm = at(&with, &["components"]).as_array().expect("a list").last().expect("LLVM");
    assert_eq!(at(llvm, &["version"]).as_str(), Some("22.1.8"));
    assert_eq!(at(llvm, &["hashes", "0", "content"]).as_str(), Some("ab"));
}

#[test]
fn a_new_key_goes_to_vault_and_only_its_public_part_is_told() {
    let folder = TempDir::new("key").expect("a folder");
    let vault = vault(&folder);
    let wrong = "a key takes a name without spaces, and its first and last day as `YYYY-MM-DD`";
    assert_eq!(create(&vault, "two words", ("2026-01-01", "2026-12-31")), Err(wrong.to_owned()));
    assert_eq!(create(&vault, "one", ("2026-01-01", "31-12-2026")), Err(wrong.to_owned()));
    assert!(!folder.join("secret").exists());
    let line = create(&vault, "one", ("2026-01-01", "2026-12-31")).expect("a key");
    let seed = vault.read().expect("the seed");
    let public = Ed25519KeyPair::from_seed(&seed).public_key();
    assert_eq!(line, format!("one {} 2026-01-01 2026-12-31", hex(&public)));
    // The key that is there is never written over.
    let why = create(&vault, "one", ("2026-01-01", "2026-12-31")).expect_err("an error");
    assert!(why.ends_with("did not write `kv/rt`: is there a key already?"), "{why}");
    assert_eq!(vault.read(), Ok(seed));
    let none = Vault { program: folder.join("none").display().to_string(), path: String::new() };
    assert!(none.read().is_err_and(|why| why.contains("does not start")));
    assert!(none.write(&seed).is_err_and(|why| why.contains("does not start")));
}

/// Publishes `version` with an answer and a `gh` with this text; gives the result, the question and what `gh` was told.
fn published(version: &str, answer: &str, text: &str) -> (Result<(), String>, String, String) {
    let folder = TempDir::new("publish").expect("a folder");
    write(&folder, "audits/security-scope.md", "## Areas\n\n| Area |\n| --- |\n| TLS |\n");
    write(&folder, "audits/2027-01-01-security-tls.md", "## Areas\n\n| Area |\n| --- |\n| TLS |\n");
    let told = folder.join("told");
    let text = format!("echo \"$*\" >> '{}'\n{text}", told.display());
    let program = program(&folder, "gh", &text);
    let plan =
        Plan { root: &folder, audits: &folder.join("audits"), folder: &folder, version, commit: "c0ffee", keys: &[] };
    let mut question = String::new();
    let mut ask = |asked: &str| {
        asked.clone_into(&mut question);
        Ok(answer.to_owned())
    };
    let files = ["a.tar.zst", MANIFEST, SIGNATURE].map(PathBuf::from);
    let done = publish(&plan, &files, &mut Publisher { program, ask: &mut ask });
    let told = fs::read_to_string(told).unwrap_or_default();
    (done, question, told)
}

#[test]
fn nothing_is_published_without_the_word_of_the_owner() {
    for answer in ["", "yes\n", "0.2\n"] {
        let (done, question, told) = published("0.2.0", answer, "");
        assert_eq!((done, told.as_str()), (Err("nothing was published".to_owned()), ""));
        assert!(question.contains("v0.2.0") && question.contains("c0ffee") && question.contains("workflow `ci`"));
        assert!(question.contains("  a.tar.zst\n"), "{question}");
    }
    let (done, _, told) = published("0.2.0", "0.2.0\n", "");
    assert_eq!(done, Ok(()));
    let start = "release create v0.2.0 --repo yadisnel/runtime-typescript --target c0ffee --title rt 0.2.0 ";
    assert!(told.starts_with(start) && !told.contains("--prerelease"), "{told}");
    assert!(told.ends_with(" a.tar.zst manifest.json manifest.json.sig\n") && told.lines().count() == 1, "{told}");
    let (done, _, _) = published("0.2.0", "0.2.0", "exit 1");
    assert!(done.is_err_and(|why| why.ends_with("did not publish v0.2.0")));
}

#[test]
fn nothing_is_published_before_the_external_audit_ends() {
    let root = TempDir::new("unaudited").expect("a folder");
    write(&root, "security-scope.md", "## Areas\n\n| Area |\n| --- |\n| TLS |\n");
    let plan = Plan { root: &root, audits: &root, folder: &root, version: "0.2.0", commit: "c0ffee", keys: &[] };
    let mut ask = |_: &str| -> Result<String, String> { panic!("nobody is asked") };
    let done = publish(&plan, &[], &mut Publisher { program: "gh".to_owned(), ask: &mut ask });
    assert!(done.is_err_and(|why| why.starts_with("a release waits for the security audit: ")));
}

#[test]
fn a_version_before_a_release_goes_to_the_channel_nightly() {
    let version = "0.3.0-nightly.1";
    let (done, _, told) = published(version, version, "");
    let lines: Vec<&str> = told.lines().collect();
    assert_eq!((done, lines.len()), (Ok(()), 2), "{told}");
    assert!(lines[0].contains("--prerelease"));
    let upload = "release upload nightly --clobber --repo yadisnel/runtime-typescript manifest.json manifest.json.sig";
    assert_eq!(lines[1], upload);
    // The first time the release of the channel does not exist.
    let (done, _, told) = published(version, version, "[ \"$2\" != upload ]");
    assert_eq!(done, Ok(()));
    assert!(told.lines().last().is_some_and(|line| line.starts_with("release create nightly --prerelease ")), "{told}");
    let (done, _, _) = published(version, version, "[ \"$3\" != nightly ]");
    assert!(done.is_err_and(|why| why.ends_with("did not change the channel `nightly`")));
}

#[test]
fn a_release_that_was_prepared_here_installs() {
    let folder = TempDir::new("installs").expect("a folder");
    place(&folder);
    let script = fs::read_to_string(repository().join("scripts/install.sh")).expect("the script");
    write(&folder, "scripts/install.sh", &script);
    let out = folder.join("dist");
    for target in TARGETS {
        built(&out, *target, "0.2.0", DAY);
    }
    write(&folder, "secret", &hex(&SEED));
    let keys = [key("one", ("2026-01-01", "2026-12-31"))];
    let plan = Plan { root: &folder, audits: &folder, folder: &out, version: "0.2.0", commit: "c0ffee", keys: &keys };
    for path in prepare(&plan, &vault(&folder)).expect("a release") {
        let to = out.join(path.file_name().expect("a name"));
        if to != path {
            fs::copy(&path, to).expect("a copy");
        }
    }
    program(&folder, "bin/uname", "if [ \"$1\" = -s ]; then echo Linux; else echo x86_64; fi");
    let tools = std::env::var("PATH").expect("PATH");
    let mut install = std::process::Command::new("sh");
    install.arg(out.join("install.sh")).arg("--from").arg(&out).arg("--verify-provenance");
    install.env("HOME", folder.join("home")).env("PATH", format!("{}:{tools}", folder.join("bin").display()));
    let done = install.output().expect("a shell");
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    assert_eq!(fs::read_to_string(folder.join("home/.rt/bin/rt")).expect("rt"), "linux-x64");
}
