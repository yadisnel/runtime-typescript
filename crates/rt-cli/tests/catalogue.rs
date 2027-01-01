//! Every code of the catalogue has a program that produces it, with what `rt check` prints for it: the
//! wrong example of its page, whose output is in `crates/rtc-tests/catalogue/`, or the program of another suite. The
//! right example gives nothing, and every code the compiler crates name has its page. The same goes for the rejected
//! programs of the strict suite and their rewrites, whose executables only Linux runs.
//! `RT_CATALOGUE_BLESS=1` writes the outputs again.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rt_project::pool::deep;
use rtc_diag::Code;
use rtc_diag::examples::examples;

#[path = "support/library.rs"]
mod library;

use library::{checked, root};

/// The codes whose program is not a text a page can hold, with the suite that has it and what the suite calls it.
const ELSEWHERE: [(Code, &str, &str); 57] = [
    (Code::AssetFont, "crates/rt-project/tests/assets.rs", "Code::AssetFont"),
    (Code::BuildAssetsTooLarge, "crates/rtc-link/tests/sections.rs", "Code::BuildAssetsTooLarge.name()"),
    (Code::BuildDynamicLib, "crates/rtc-link/tests/inputs.rs", "Code::BuildDynamicLib.name()"),
    (Code::BuildLink, "crates/rtc-link/tests/link.rs", "Code::BuildLink.name()"),
    (Code::BuildStatic, "crates/rtc-resolve/tests/still_site.rs", "BUILD_STATIC"),
    (Code::BuildTargetMissing, "crates/rtc-link/tests/inputs.rs", "Code::BuildTargetMissing.name()"),
    (Code::BuildUnsupported, "crates/rt-cli/tests/build.rs", "build::unsupported"),
    (Code::ComptimeDeniedClock, "crates/rt-cli/tests/comptime_confined.rs", "comptime::denied-clock"),
    (Code::ComptimeDeniedNetwork, "crates/rtc-codegen-harness/tests/confine_linux.rs", "Denied::Network"),
    (Code::ComptimeDeniedProcess, "crates/rtc-codegen-harness/tests/confine_linux.rs", "Denied::Process"),
    (Code::ComptimeDeniedRead, "crates/rt-cli/tests/comptime_confined.rs", "comptime::denied-read"),
    (Code::ComptimeDeniedWrite, "crates/rtc-codegen-harness/tests/confine_linux.rs", "Denied::Write"),
    (Code::ComptimeMemory, "crates/rt-cli/tests/comptime_confined.rs", "comptime::memory"),
    (Code::ComptimeNotReproducible, "crates/rtc-comptime/tests/programs/main.rs", "Denied::Varying"),
    (Code::ComptimeSandboxUnavailable, "crates/rt-cli/tests/comptime_unconfined.rs", "comptime::sandbox-unavailable"),
    (Code::ComptimeThrew, "crates/rt-cli/tests/comptime_confined.rs", "comptime::threw"),
    (Code::ComptimeTimeout, "crates/rt-cli/tests/comptime_confined.rs", "comptime::timeout"),
    (Code::DepArchive, "crates/rt-pkg/tests/packages/prepare.rs", "dep::archive"),
    (Code::DepChecksum, "crates/rt-cli/tests/packages/deps.rs", "dep::checksum"),
    (Code::DepConflict, "crates/rt-cli/tests/packages/deps.rs", "dep::conflict"),
    (Code::DepLocked, "crates/rt-cli/tests/packages/deps.rs", "dep::locked"),
    (Code::DepNotFound, "crates/rt-cli/tests/packages/deps.rs", "dep::not-found"),
    (Code::DepNpm, "crates/rt-cli/tests/packages/deps.rs", "dep::npm"),
    (Code::DepProvenance, "crates/rt-pkg/tests/packages/signatures.rs", "dep::provenance"),
    (Code::DepSignature, "crates/rt-pkg/tests/packages/signatures.rs", "dep::signature"),
    (Code::DepSource, "crates/rt-cli/tests/packages/deps.rs", "dep::source"),
    (Code::FfiAbiMismatch, "crates/rt-cli/tests/crates.rs", "ffi::abi-mismatch"),
    (Code::FfiBuild, "crates/rt-cli/tests/crates.rs", "ffi::build"),
    (Code::FfiDeclaration, "crates/rt-cli/tests/crates.rs", "ffi::declaration"),
    (Code::FfiNativeDenied, "crates/rt-cli/tests/crates.rs", "ffi::native-denied"),
    (Code::FfiStaticMut, "crates/rt-cli/tests/crates.rs", "ffi::static-mut"),
    (Code::FfiUnsupportedType, "crates/rt-cli/tests/crates.rs", "ffi::unsupported-type"),
    (Code::FnNotSerializable, "crates/rt-cli/tests/functions.rs", "fn::not-serializable"),
    (Code::ModuleBoundary, "crates/rt-cli/tests/packages/workspaces.rs", "module::boundary"),
    (Code::ModuleInternal, "crates/rt-cli/tests/packages/workspaces.rs", "module::internal"),
    (Code::ModuleNotExported, "crates/rt-cli/tests/packages/workspaces.rs", "module::not-exported"),
    (Code::ModulePackageCycle, "crates/rt-cli/tests/packages/workspaces.rs", "module::package-cycle"),
    (Code::ModuleRtxExperimental, "crates/rt-cli/tests/rtx.rs", "module::rtx-experimental"),
    (Code::ModuleRtxStable, "crates/rt-cli/tests/rtx.rs", "module::rtx-stable"),
    (Code::ModuleServerInClient, "crates/rt-project/tests/islands/server.rs", "Code::ModuleServerInClient"),
    (Code::ProjectLock, "crates/rt-pkg/tests/lock.rs", "project::lock"),
    (Code::ProjectManifest, "crates/rt-project/tests/manifest.rs", "project::manifest"),
    (Code::ProjectTsconfigDrift, "crates/rt-cli/tests/check.rs", "project::tsconfig-drift"),
    (Code::SqlNotPrepared, "crates/rt-cli/tests/sql.rs", "sql::not-prepared"),
    (Code::SqlParamType, "crates/rt-cli/tests/sql.rs", "sql::param-type"),
    (Code::SqlRefused, "crates/rt-cli/tests/sql.rs", "sql::refused"),
    (Code::SqlRowMismatch, "crates/rt-cli/tests/sql.rs", "sql::row-mismatch"),
    (Code::SqlUnknownColumn, "crates/rt-cli/tests/sql.rs", "sql::unknown-column"),
    (Code::RouteHost, "crates/rtc-resolve/tests/entries.rs", "ROUTE_HOST"),
    (Code::RouteMiddleware, "crates/rt-cli/tests/routes.rs", "route::middleware"),
    (Code::RouteParameter, "crates/rt-cli/tests/routes.rs", "route::parameter"),
    (Code::RouteSameCanonical, "crates/rt-cli/tests/seo.rs", "route::same-canonical"),
    (Code::SqlConcatenation, "crates/rtc-tests/sql/rejected/concatenation.expected", "sql::concatenation"),
    (Code::SqlQuotedParameter, "crates/rtc-tests/sql/rejected/quotes.expected", "sql::quoted-parameter"),
    (Code::SyntaxInvalidUtf8, "crates/rtc-tests/syntax/211-invalid-utf8-lone-continuation.expected", "invalid-utf8"),
    (Code::SyntaxTooDeep, "crates/rtc-tests/syntax/214-too-deep-parentheses.expected", "too-deep"),
    (
        Code::SyntaxTooLarge,
        "crates/rtc-syntax/src/parse.rs",
        "assert_eq!(parsed.diagnostics[0].code, codes::TOO_LARGE)",
    ),
];

/// What is wrong with the output of a code.
fn problem(code: Code, bless: bool) -> Option<String> {
    let name = code.name();
    let page = examples(code.page());
    let [wrong, right] = page.as_slice() else { return Some(format!("{name}: no wrong and right examples")) };
    let (codes, output) = checked(&wrong.files);
    if !codes.contains(&name) {
        return Some(format!("{name}: the wrong example gives {codes:?}"));
    }
    let (codes, _) = checked(&right.files);
    if !codes.is_empty() {
        return Some(format!("{name}: the right example gives {codes:?}"));
    }
    let path = root().join("crates/rtc-tests/catalogue").join(format!("{}.expected", name.replace("::", "/")));
    if bless {
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(&path, &output).expect("the output");
    }
    let expected = fs::read_to_string(&path).unwrap_or_default();
    (expected != output).then(|| format!("{name}: {}\n{output}", path.display()))
}

#[test]
fn every_code_has_a_program_with_its_output() {
    let elsewhere: Vec<Code> = ELSEWHERE.iter().map(|(code, ..)| *code).collect();
    let bless = std::env::var_os("RT_CATALOGUE_BLESS").is_some();
    // `crates/rt-lint/tests/corpus.rs` runs the lint rules over the examples of their pages.
    let is_rule = |code: Code| code.name().starts_with("lint::");
    let of_pages = Code::all().filter(|code| !elsewhere.contains(code) && !is_rule(*code));
    let problems: Vec<String> = deep(|| of_pages.filter_map(|code| problem(code, bless)).collect());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The modules of a program of the strict suite: the file `<name>.ts`, or those of the folder `<name>`.
fn program(folder: &Path, name: &str) -> Vec<(String, String)> {
    let read = |path: &Path| fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let row = folder.join(name);
    if !row.is_dir() {
        return vec![("src/main.ts".to_owned(), read(&folder.join(format!("{name}.ts"))))];
    }
    let modules = fs::read_dir(&row).expect("a program").map(|entry| entry.expect("a module").path());
    let called = |path: &Path| format!("src/{}", path.file_name().expect("a name").to_string_lossy());
    modules.map(|path| (called(&path), read(&path))).collect()
}

/// What is wrong with a rejected program of the strict suite, whose expected output is in the file `path`.
fn rejected_problem(path: &Path, bless: bool) -> Option<String> {
    let folder = path.parent().expect("a folder");
    let name = path.file_stem().expect("a name").to_string_lossy();
    let (_, output) = checked(&program(folder, &name));
    let (codes, _) = checked(&program(folder, &format!("{name}.fixed")));
    if !codes.is_empty() {
        return Some(format!("{name}: the rewrite gives {codes:?}"));
    }
    if bless {
        fs::write(path, &output).expect("the output");
    }
    let expected = fs::read_to_string(path).expect("the expected output");
    (expected != output).then(|| format!("{name}:\n{output}"))
}

#[test]
fn the_rejected_programs_of_the_strict_suite_print_what_it_expects() {
    let bless = std::env::var_os("RT_CATALOGUE_BLESS").is_some();
    let folder = root().join("crates/rtc-tests/strict/rejected");
    let paths = fs::read_dir(folder).expect("the suite").map(|entry| entry.expect("an entry").path());
    let expected: Vec<PathBuf> = paths.filter(|path| path.extension().is_some_and(|e| e == "expected")).collect();
    assert!(expected.len() > 40, "{}", expected.len());
    let problems: Vec<String> = deep(|| expected.iter().filter_map(|path| rejected_problem(path, bless)).collect());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_code_of_another_suite_is_in_it() {
    for (code, suite, called) in ELSEWHERE {
        let text = fs::read_to_string(root().join(suite)).expect("the suite");
        assert!(text.contains(called), "{} is not in {suite}", code.name());
        assert!(examples(code.page()).is_empty(), "{} has examples in its page", code.name());
    }
}

#[test]
fn every_output_is_of_a_code() {
    let folder = root().join("crates/rtc-tests/catalogue");
    let mut found = BTreeSet::new();
    for family in fs::read_dir(folder).expect("the outputs").map(|entry| entry.expect("a family").path()) {
        for output in fs::read_dir(&family).expect("a family").map(|entry| entry.expect("an output").path()) {
            let part = |path: &Path| path.file_stem().expect("a name").to_string_lossy().into_owned();
            found.insert(format!("{}::{}", part(&family), part(&output)));
        }
    }
    let unknown: Vec<&String> = found.iter().filter(|name| Code::from_name(name).is_none()).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}

/// The `"family::name"` strings of the sources under `folder`.
fn named(folder: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            named(&path, out);
            continue;
        }
        let text = fs::read_to_string(&path).expect("a source file");
        let quoted = text.split('"').filter(|piece| {
            piece.split_once("::").is_some_and(|(family, name)| {
                let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
                word(family) && word(name)
            })
        });
        out.extend(quoted.map(str::to_owned));
    }
}

#[test]
fn every_code_of_the_compiler_has_its_page() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut used = BTreeSet::new();
    for name in ["rt-cli", "rtc-hints", "rtc-resolve", "rtc-syntax", "rtc-types"] {
        named(&crates.join(name).join("src"), &mut used);
    }
    assert!(used.len() > 80, "{} codes found", used.len());
    let missing: Vec<&String> = used.iter().filter(|code| Code::from_name(code).is_none()).collect();
    assert!(missing.is_empty(), "without a page: {missing:?}");
}
