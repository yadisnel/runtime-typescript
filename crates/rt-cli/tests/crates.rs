//! The Rust crates of a project: the modules that `rt check` writes, the errors at their places and an executable
//! with a crate inside. The Rust of the machine compiles them, without the network.

mod program;
mod support;

use rt_pkg_test::Registry;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use program::{install_start, undefined};
use rt_pkg::archive::{CHECKSUM, checksum};
use support::{MANIFEST, Project, Ran};

#[path = "toolchain/mod.rs"]
mod toolchain;

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

const CRATE: &str = "[package]\nname = \"image-tools\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
    [dependencies]\nrt = \"0.1\"\n";

const LIBRARY: &str = "\
/// Makes an image smaller.
#[rt::export(blocking)]
pub fn thumbnail(png: &[u8], width: u32) -> Vec<u8> {
    png.iter().copied().take(width as usize).collect()
}

/// The size of an image.
#[rt::export]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[rt::export]
pub fn size_of(png: &[u8]) -> Result<Size, std::num::TryFromIntError> {
    Ok(Size { width: png.len().try_into()?, height: 1 })
}
";

const MAIN: &str = "\
import { size_of, thumbnail } from \"crate:image-tools\";

export default {
  async fetch(): Promise<Response> {
    const small = await thumbnail(new Uint8Array([1, 2, 3]), 2);
    return new Response(`${size_of(small).width}`);
  },
};
";

/// Copies a folder of the repository, without what cargo makes.
fn copy(project: &Project, from: &str, to: &str) {
    for entry in fs::read_dir(Path::new(REPOSITORY).join(from)).expect("a folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        if path.is_dir() {
            copy(project, &format!("{from}/{name}"), &format!("{to}/{name}"));
        } else {
            project.write(&format!("{to}/{name}"), &fs::read(&path).expect("a file"));
        }
    }
}

/// A project with a crate, and a toolchain with the library and the crates that an author uses.
fn app(main: &str, library: &str) -> Project {
    let project = Project::app(&[
        ("src/main.ts", main),
        ("native/image/Cargo.toml", CRATE),
        ("native/image/src/lib.rs", library),
    ]);
    let manifest = format!("{MANIFEST}\n[crates]\nimage-tools = {{ path = \"native/image\" }}\n");
    project.write("rt.toml", manifest.as_bytes());
    toolchain::install(&project);
    install_start(&project, &BTreeSet::new());
    copy(&project, "std", "toolchain/std");
    for name in ["rt-native", "rt-export", "rt-export-syn"] {
        copy(&project, &format!("crates/{name}"), &format!("toolchain/crates/{name}"));
    }
    let workspace = fs::read(Path::new(REPOSITORY).join("crates/rt-native/toolchain.toml")).expect("the manifest");
    project.write("toolchain/crates/Cargo.toml", &workspace);
    project
}

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.0.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

#[test]
fn a_program_imports_a_crate() {
    let project = app(MAIN, LIBRARY);
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let module = read(&project, ".rt/types/crate/image-tools.ts");
    assert!(module.contains("/** Makes an image smaller. */\nexport async function thumbnail("), "{module}");
    assert!(module.contains("export interface Size {\n  width: u32;\n  height: u32;\n}"), "{module}");
    assert!(read(&project, ".rt/types/crate/image-tools/native.ts").contains("rt_ffi_image_tools_thumbnail("));
    // Nothing of the registry of Rust takes part.
    assert!(!project.0.join("rt.lock").exists());

    // The runtime of the test has none of the functions that the crate and the library call.
    let ran = project.rt("build --offline --target linux-arm64");
    let missing = undefined(&ran);
    assert!(missing.contains("rt_ffi_start") && missing.contains("rt_ffi_throw"), "{}", ran.err);
    // The crate has its own standard library of Rust: what it lacks is of the C library and of the runtime.
    let is_of_rust = |name: &&String| name.starts_with("_ZN") || name.starts_with("_R") || name.starts_with("__rust");
    assert_eq!(missing.iter().find(is_of_rust), None);
    install_start(&project, &missing);
    let ran = project.rt("build --offline --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.contains("built `dist/app`"), "{}", ran.err);
    assert!(project.rt("build --offline --target linux-arm64").err.contains("is up to date"));

    // Another body of a function is another executable, although its module is the same.
    project.write("native/image/src/lib.rs", LIBRARY.replace("height: 1", "height: 2").as_bytes());
    let ran = project.rt("build --offline --target linux-arm64");
    assert!(ran.code == 0 && ran.err.contains("built `dist/app`"), "{}", ran.err);

    // A crate that the project no longer names leaves nothing.
    project.write("rt.toml", MANIFEST.as_bytes());
    project.write("src/main.ts", b"export const one = 1;\n");
    assert_eq!(project.rt("check --offline").code, 0);
    assert!(!project.0.join(".rt/types/crate/image-tools.ts").exists());
    assert!(!project.0.join(".rt/types/crate/image-tools/native.ts").exists());
}

#[test]
fn what_is_wrong_in_a_crate_is_told_at_its_place() {
    let main = "import { pair } from \"crate:image-tools\";\n\nexport const one = pair();\n";
    let project = app(main, "#[rt::export]\npub fn pair() -> (u32, u32) {\n    (1, 2)\n}\n");
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 1, "{}", ran.err);
    assert!(ran.err.contains("ffi::unsupported-type") && ran.err.contains("image/src/lib.rs:2:"), "{}", ran.err);

    project.write("native/image/src/lib.rs", b"#[rt::export]\npub fn pair() -> u32 {\n    \"one\"\n}\n");
    let ran = project.rt("check --offline");
    assert!(ran.code == 1 && ran.err.contains("ffi::build"), "{}", ran.err);
    assert!(ran.err.contains("mismatched types") && ran.err.contains("image/src/lib.rs:3:"), "{}", ran.err);

    // A type of the crate that it does not export.
    let hidden =
        "pub struct Size {\n    pub width: u32,\n}\n\n#[rt::export]\npub fn pair() -> Vec<Size> {\n    Vec::new()\n}\n";
    project.write("native/image/src/lib.rs", hidden.as_bytes());
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 1, "{}", ran.err);

    let shared = "use std::sync::Mutex;\n\nstatic COUNT: Mutex<u32> = Mutex::new(0);\n\n#[rt::export]\n\
        pub fn pair() -> u32 {\n    COUNT.lock().map_or(0, |count| *count)\n}\n";
    project.write("native/image/src/lib.rs", shared.as_bytes());
    let ran = project.rt("check --offline");
    assert!(ran.code == 0 && ran.err.contains("ffi::static-mut"), "{}", ran.err);
    assert!(ran.err.contains("native/image/src/lib.rs:3:1"), "{}", ran.err);
    assert_eq!(project.rt("check --offline --deny-warnings").code, 1);
    // On the pool, where nobody else waits, it is right.
    let blocking = shared.replace("rt::export]", "rt::export(blocking)]");
    project.write("native/image/src/lib.rs", blocking.as_bytes());
    project.write("src/main.ts", main.replace("= pair", "= await pair").as_bytes());
    let ran = project.rt("check --offline --deny-warnings");
    assert_eq!(ran.code, 0, "{}", ran.err);

    // A crate that stops exporting has an empty module.
    project.write("native/image/src/lib.rs", b"pub fn pair() -> u32 {\n    1\n}\n");
    let ran = project.rt("check --offline");
    assert!(ran.code == 1 && !read(&project, ".rt/types/crate/image-tools.ts").contains("pair"), "{}", ran.err);

    project.write("native/image/Cargo.toml", CRATE.replace("rt = \"0.1\"", "rt = \"7\"").as_bytes());
    let ran = project.rt("check --offline");
    assert!(ran.code == 1 && ran.err.contains("ffi::abi-mismatch"), "{}", ran.err);
}

/// Adds a version of a crate to a copy of the registry of Rust, which cargo reads without the network.
fn publish(project: &Project, version: &str, library: &str) {
    let name = format!("image-tools-{version}");
    let manifest = CRATE.replace("0.1.0", version) + "\n[lib]\npath = \"lib.rs\"\n";
    project.write(&format!("sources/{name}/Cargo.toml"), manifest.as_bytes());
    project.write(&format!("sources/{name}/lib.rs"), library.as_bytes());
    let index = "registry/index/im/ag/image-tools";
    let old = fs::read_to_string(project.0.join(index)).unwrap_or_default();
    project.write(index, b"");
    let archive = project.0.join(format!("registry/{name}.crate"));
    let mut tar = Command::new("tar");
    tar.env("COPYFILE_DISABLE", "1").arg("-czf").arg(&archive).arg("-C").arg(project.0.join("sources")).arg(&name);
    assert!(tar.status().expect("tar runs").success());
    let sum = checksum(&fs::read(&archive).expect("the archive")).replace(CHECKSUM, "");
    let rt = "{\"name\":\"rt\",\"req\":\"^0.1\",\"features\":[],\"optional\":false,\"default_features\":true,\
              \"target\":null,\"kind\":\"normal\"}";
    let line = format!(
        "{{\"name\":\"image-tools\",\"vers\":\"{version}\",\"deps\":[{rt}],\"cksum\":\"{sum}\",\"features\":{{}},\
         \"yanked\":false}}\n"
    );
    project.write(index, (old + &line).as_bytes());
    // Cargo reads the settings of the folder where the command runs.
    let source =
        "[source.crates-io]\nreplace-with = \"of-the-test\"\n\n[source.of-the-test]\nlocal-registry = \"registry\"\n";
    project.write(".cargo/config.toml", source.as_bytes());
}

#[test]
fn a_crate_of_the_registry_is_in_the_lock() {
    let main = "import { answer } from \"crate:image-tools\";\n\nexport const one = answer();\n";
    let library = |value: u32| format!("#[rt::export]\npub fn answer() -> u32 {{\n    {value}\n}}\n");
    let project = app(main, LIBRARY);
    publish(&project, "0.5.1", &library(1));
    let asks = format!("{MANIFEST}\n[crates]\nimage-tools = {{ crate = \"0.5\" }}\n");
    project.write("rt.toml", asks.as_bytes());
    let ran = project.rt("check --offline --locked");
    assert!(ran.code == 1 && ran.err.contains("dep::locked"), "{}", ran.err);
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let lock = read(&project, "rt.lock");
    assert!(lock.contains("[[crate]]\nname = \"image-tools\"\nversion = \"0.5.1\"\n"), "{lock}");

    // Another project of the same user, or the same one without what rt wrote, takes what was compiled.
    let compiled = || {
        let folder = project.0.join("user-cache/rt/crates/release/deps");
        let files = fs::read_dir(folder).expect("the cache").map(|entry| entry.expect("a file").path());
        let of_crate = files.filter(|path| path.to_string_lossy().contains("libimage_tools"));
        of_crate
            .map(|path| (fs::metadata(&path).and_then(|about| about.modified()).expect("a time"), path))
            .collect::<BTreeSet<_>>()
    };
    let before = compiled();
    assert!(!before.is_empty());
    // The lock keeps the version when there is a higher one.
    publish(&project, "0.5.2", &library(2));
    fs::remove_dir_all(project.0.join(".rt")).expect("the folder");
    assert_eq!(project.rt("check --offline --locked").code, 0);
    assert_eq!(read(&project, "rt.lock"), lock);
    assert_eq!(compiled(), before);

    let ran = project.rt("update image-tools --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.contains("image-tools") && ran.err.contains("0.5.2"), "{}", ran.err);
    assert!(read(&project, "rt.lock").contains("version = \"0.5.2\""));
    let ran = project.rt("update image-tools --precise 0.5.1 --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(read(&project, "rt.lock"), lock);
    let unknown = Ran::new(2, "", "error: `rt.lock` has no package `nothing`\n\nSee `rt help update`.\n");
    assert_eq!(project.rt("update nothing --offline"), unknown);

    // Without the crate, the lock has none.
    project.write("rt.toml", MANIFEST.as_bytes());
    project.write("src/main.ts", b"export const one = 1;\n");
    assert_eq!(project.rt("check --offline").code, 0);
    assert!(!read(&project, "rt.lock").contains("[[crate]]"));

    let ran = project.rt("add --crate image-tools@0.5 --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(read(&project, "rt.lock").contains("version = \"0.5.2\""), "{}", ran.err);
    // A version that nobody has changes nothing.
    let manifest = read(&project, "rt.toml");
    let ran = project.rt("add --crate image-tools@7 --offline");
    assert_eq!(ran.code, 1, "{}", ran.err);
    assert_eq!(read(&project, "rt.toml"), manifest);
    assert_eq!(project.rt("remove image-tools --offline").code, 0);
    assert!(!read(&project, "rt.lock").contains("[[crate]]"));
}

#[test]
fn a_crate_of_the_project_is_added_and_removed() {
    let project = app(MAIN, LIBRARY);
    project.write("rt.toml", MANIFEST.as_bytes());
    let said = "[crates] image-tools = { path = \"native/image\" }\n";
    assert_eq!(project.rt("add image-tools --crate --path native/image"), Ran::new(0, "", said));
    assert_eq!(project.rt("check --offline").code, 0);
    assert_eq!(project.rt("remove image-tools"), Ran::new(0, "", ""));
    assert!(!read(&project, "rt.toml").contains("image-tools"));
    // The crate says its own name.
    assert_eq!(project.rt("add --crate --path native/image"), Ran::new(0, "", said));
    for (line, why) in [
        ("add image-tools@1 --crate --path native/image", "has the version of its folder"),
        ("add one two --crate --path native/image", "have one package"),
        ("add --crate --path native/image --dev", "without `--dev`"),
        ("add --crate --path native/image --git x", "comes from one place"),
    ] {
        let ran = project.rt(line);
        assert!(ran.code == 2 && ran.err.contains(why), "{line}: {}", ran.err);
    }
    project.write("native/other/Cargo.toml", b"[workspace]\n");
    for (folder, why) in [("native/none", "cannot read"), ("native/other", "has no `[package]`")] {
        let ran = project.rt(&format!("add --crate --path {folder}"));
        assert!(ran.code != 0 && ran.err.contains(why), "{folder}: {}", ran.err);
    }
}

/// The Adler-32 of zlib, declared as the contract says.
const CHECKSUMS: &str = "\
declare module \"c:checksums\" {
  /* Of zlib. */
  export function adler32(start: u64, bytes: Bytes, length: u32): u64; /* @link sums @header zlib.h */
  /** @blocking */
  export function named(name: string): string | undefined;
}
";

/// The error of a project whose `[security]` is `security`.
fn denied(project: &Project, security: &str) -> String {
    let crates = "[crates]\nimage-tools = { path = \"native/image\" }\n";
    project.write("rt.toml", format!("{MANIFEST}\n{crates}[security]\n{security}\n").as_bytes());
    let ran = project.rt("check --offline");
    assert_eq!(ran.code != 0, ran.err.contains("ffi::native-denied"), "{}", ran.err);
    ran.err
}

#[test]
fn a_project_says_what_native_code_it_allows() {
    let library = format!("{LIBRARY}\npub fn first(of: &[u8]) -> u8 {{\n    unsafe {{ *of.get_unchecked(0) }}\n}}\n");
    let project = app(MAIN, &library);
    project.write("native/checksums.d.ts", CHECKSUMS.as_bytes());

    let err = denied(&project, "native = \"deny\"");
    assert!(err.contains("does not allow native code, and it has the crate `image-tools`"), "{err}");
    let err = denied(&project, "native = \"allow-list\"");
    assert!(err.contains("`security.native_allow` does not have the crate `image-tools`"), "{err}");
    let err = denied(&project, "native = \"allow-list\"\nnative_allow = [\"image-tools\"]");
    assert!(err.contains("`security.native_allow` does not have the C library `checksums`"), "{err}");
    let ran = project.rt("build --offline --target linux-arm64");
    assert!(ran.code == 1 && ran.err.contains("ffi::native-denied"), "{}", ran.err);

    let err = denied(&project, "native = \"allow-list\"\nnative_allow = [\"image-tools\", \"checksums\"]");
    assert!(err.contains("no errors"), "{err}");
    let ran = project.rt("check --security --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.ends_with("\ncrate image-tools 0.1.0 (unsafe: 1)\nlibrary checksums (C)\n"), "{}", ran.out);
    // The audit has the same list, after the advisories of the registry.
    let registry = Registry::new();
    let manifest = read(&project, "rt.toml") + &registry.table();
    project.write("rt.toml", manifest.as_bytes());
    assert_eq!(project.rt("audit --json").out, "[]\n");
    let ran = project.rt("audit --offline");
    assert_eq!(ran.out, "crate image-tools 0.1.0 (unsafe: 1)\nlibrary checksums (C)\n", "{}", ran.err);
}

#[test]
fn a_program_calls_a_c_library() {
    let main = "import { adler32, named } from \"c:checksums\";\nimport { Bytes } from \"rt:bytes\";\n\n\
        export default {\n  async fetch(): Promise<Response> {\n    const name = (await named(\"a\")) ?? \"none\";\n    \
        return new Response(`${name}${adler32(1, Bytes.from(\"abc\"), 3)}`);\n  },\n};\n";
    let project = app(main, LIBRARY);
    project.write("rt.toml", MANIFEST.as_bytes());
    project.write("native/checksums.d.ts", CHECKSUMS.as_bytes());
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let module = read(&project, ".rt/types/c/checksums.ts");
    assert!(module.contains("export function adler32(start: u64, bytes: Bytes | Uint8Array, length: u32): u64"));
    assert!(module.contains("export async function named(name: string): Promise<string | undefined>"), "{module}");

    let ran = project.rt("build --offline --target linux-arm64");
    assert!(ran.code == 1 && ran.err.contains("build::dynamic-lib") && ran.err.contains("`libsums.a`"), "{}", ran.err);
    project.write("native/linux-arm64/libsums.a", &toolchain::empty_archive());
    let missing = undefined(&project.rt("build --offline --target linux-arm64"));
    assert!(missing.contains("adler32") && missing.contains("named"), "{missing:?}");
    install_start(&project, &missing);
    let ran = project.rt("build --offline --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);

    project.write("native/checksums.d.ts", CHECKSUMS.replace("Bytes,", "object,").as_bytes());
    let ran = project.rt("check --offline");
    assert!(ran.code == 1 && ran.err.contains("ffi::unsupported-type"), "{}", ran.err);
    assert!(ran.err.contains("native/checksums.d.ts:3:"), "{}", ran.err);
    project.write("native/checksums.d.ts", CHECKSUMS.replace("function named", "named").as_bytes());
    let ran = project.rt("check --offline");
    assert!(ran.code == 1 && ran.err.contains("ffi::declaration"), "{}", ran.err);
}

#[test]
fn a_crate_is_the_one_that_the_project_names() {
    let main = "import { size_of } from \"crate:image-tools\";\n\nexport default {\n  async fetch(): Promise<Response> {\n    \
        return new Response(`${size_of(new Uint8Array([1])).width}`);\n  },\n};\n";
    let project = app(main, LIBRARY);
    // Another version of it, which the crate needs for itself.
    let old = CRATE.replace("0.1.0", "0.0.1");
    project.write("native/old/Cargo.toml", old.as_bytes());
    project.write("native/old/src/lib.rs", b"#[rt::export]\npub fn old_size() -> u32 {\n    1\n}\n");
    let own = format!("{CRATE}old = {{ package = \"image-tools\", path = \"../old\" }}\n");
    project.write("native/image/Cargo.toml", own.as_bytes());
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let module = read(&project, ".rt/types/crate/image-tools.ts");
    assert!(module.contains("function size_of(") && !module.contains("old_size"), "{module}");
}

#[test]
fn a_c_function_that_waits_is_found_where_it_is_called() {
    let declared = |of_sleep: &str| {
        format!(
            "declare module \"c:unistd\" {{\n  /** @link c */\n  {of_sleep}\n  \
             export function sleep(seconds: u32): u32;\n  export function getpid(): i32;\n}}\n"
        )
    };
    let main = |call: &str| {
        format!(
            "import {{ sleep }} from \"c:unistd\";\n\nexport default {{\n  async fetch(): Promise<Response> {{\n    \
             return new Response(`${{{call}}}`);\n  }},\n}};\n"
        )
    };
    let project = app(&main("sleep(1)"), LIBRARY);
    project.write("rt.toml", MANIFEST.as_bytes());
    project.write("native/unistd.d.ts", declared("").as_bytes());
    let ran = project.rt("check --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let ran = project.rt("lint");
    assert_eq!(ran.code, 1, "{}", ran.err);
    assert!(ran.err.contains("lint::blocking-call") && ran.err.contains("src/main.ts:5:"), "{}", ran.err);
    assert!(!ran.err.contains(".rt/types"), "nobody wrote those modules: {}", ran.err);

    project.write("src/main.ts", main("await sleep(1)").as_bytes());
    project.write("native/unistd.d.ts", declared("// @blocking").as_bytes());
    assert_eq!(project.rt("check --offline").code, 0);
    let ran = project.rt("lint");
    assert_eq!(ran.code, 0, "{}", ran.err);
}
