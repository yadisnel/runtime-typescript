//! The compiled code of a package, which a project takes from the registry.

use std::fs;
use std::path::Path;

use rt_pkg::archive::Files;
use rt_pkg::lock::Lock;
use rt_pkg::verify::Compiled;
use rt_pkg_test::{Registry, manifest};

use crate::support::{Project, Ran};
use crate::toolchain::install;

const MAIN: &str = "import { version } from \"dates\";\nconsole.log(version);\n";
const BUILD: &str = "build --target linux-arm64 --timings";
/// The cache of the package.
const KEPT: &str = "user-cache/rt/deps/dates@1.0.0";

/// Two projects with the same toolchain and the same program, whose package is in a registry.
fn projects(registry: &Registry) -> Project {
    let text = manifest("shop", "1.0.0", "dates = \"1\"")
        + "\n[observability]\nmetrics = false\ntraces = false\n"
        + &registry.table();
    let files = [("a/rt.toml", &*text), ("a/src/main.ts", MAIN), ("b/rt.toml", &text), ("b/src/main.ts", MAIN)];
    let project = Project::new(&files);
    install(&project);
    project
}

fn built(project: &Project, folder: &str) -> Ran {
    let ran = project.rt_in(folder, BUILD);
    assert_eq!(ran.code, 0, "{}", ran.err);
    ran
}

/// Whether the module of the package came from the cache.
fn is_cached(ran: &Ran) -> bool {
    let line = ran.err.lines().find(|line| line.contains("  dates/"));
    line.unwrap_or_else(|| panic!("no module of the package: {}", ran.err)).ends_with(" (cache)")
}

/// The files of a folder, by their path in it.
fn files(folder: &Path, prefix: &str, out: &mut Files) {
    for entry in fs::read_dir(folder).expect("the cache").flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            files(&entry.path(), &format!("{name}/"), out);
        } else {
            out.insert(name, fs::read(entry.path()).expect("a file"));
        }
    }
}

/// The paths of the compiled code that were asked for.
fn asked(registry: &Registry) -> Vec<String> {
    registry.asked().into_iter().filter(|path| path.contains("/ir/")).collect()
}

#[test]
fn a_project_takes_the_compiled_code_of_its_packages() {
    let registry = Registry::new();
    registry.publish("dates", "1.0.0", "");
    let project = projects(&registry);
    let path = format!("/api/v1/packages/_/dates/1.0.0/ir/linux-arm64?toolchain={}", env!("CARGO_PKG_VERSION"));
    assert!(!is_cached(&built(&project, "a")), "the registry has not built it");
    assert_eq!(asked(&registry), [&*path]);

    // The registry has what the first project left, and the machine nothing.
    let mut code = Files::new();
    files(&project.0.join(KEPT), "", &mut code);
    code.retain(|path, _| path.starts_with("v1/"));
    let lock = Lock::read(&project.0.join("a")).expect("the lock").expect("a lock");
    let source = lock.packages[0].checksum.as_deref().expect("a checksum");
    let toolchain = env!("CARGO_PKG_VERSION");
    let compiled = Compiled { name: "dates", version: "1.0.0", source, target: "linux-arm64", toolchain };
    registry.compile(&compiled, &code);
    fs::remove_dir_all(project.0.join("user-cache")).expect("the cache");
    assert!(is_cached(&built(&project, "b")));
    assert_eq!(asked(&registry), [&*path]);

    // Another program asks for nothing more.
    project.write("b/src/main.ts", (MAIN.to_owned() + "console.log(1);\n").as_bytes());
    assert!(is_cached(&built(&project, "b")));
    assert_eq!(asked(&registry), Vec::<String>::new());
}

#[test]
fn a_build_that_keeps_a_package_leaves_the_code_of_all_that_it_exports() {
    const CODE: &str = "export function sum(most: number): number {\n  return most < 1 ? 0 : most + sum(most - 1);\n}\n\
        export function first<T>(items: T[]): T | undefined {\n  return items[0];\n}\n\
        export interface Shape {\n  side: number;\n}\n";
    let registry = Registry::new();
    let text = manifest("dates", "1.0.0", "");
    let all = [("rt.toml", &*text), ("src/mod.ts", CODE)];
    let all = all.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    registry.put("dates", "1.0.0", "", "", &Files::from(all));
    let project = projects(&registry);
    project.write("a/src/main.ts", b"import \"dates\";\n");
    built(&project, "a");
    let ran = project.rt_in("a", "build --target linux-arm64 --keep dates");
    assert_eq!(ran.code, 0, "{}", ran.err);
    project.write("b/src/main.ts", b"import { sum } from \"dates\";\nconsole.log(sum(4));\n");
    assert!(is_cached(&built(&project, "b")));
}

#[test]
fn a_package_whose_code_is_of_another_source_is_compiled_here() {
    let registry = Registry::new();
    registry.publish("dates", "1.0.0", "");
    let project = projects(&registry);
    let toolchain = env!("CARGO_PKG_VERSION");
    let other = Compiled { name: "dates", version: "1.0.0", source: "sha256:00", target: "linux-arm64", toolchain };
    registry.compile(&other, &Files::from([("v1/obj/a.o".to_owned(), Vec::new())]));
    let ran = built(&project, "a");
    let warning = format!("warning: `{}` did not sign the compiled code of `dates` 1.0.0: ", registry.address);
    assert!(ran.err.contains(&warning) && ran.err.contains("; `dates` is compiled here\n"), "{}", ran.err);
    assert!(!is_cached(&ran));

    fs::remove_dir_all(project.0.join("user-cache/rt/deps")).expect("the cache");
    asked(&registry);
    let ran = project.rt_in("b", "build --target linux-arm64 --offline");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(asked(&registry), Vec::<String>::new());
}
