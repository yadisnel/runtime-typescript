//! `cargo xtask test` (001 FR-009): builds every test executable with `cargo test --no-run`, then runs each one in its
//! crate's folder. A test program with its own `main` that a script drives (a server the script queries) is run
//! through that script, declared in the crate's `Cargo.toml`:
//!
//! ```toml
//! [package.metadata.rt.test-drivers]
//! metrics_tester = ["python3", "tests/data/prometheus_test.py", "--exporter", "{bin}"]
//! ```
//!
//! Drivers apply on Linux, the only platform (D-002). Elsewhere a driven program is empty, like every
//! Linux-only test, and runs by itself.
//!
//! After the executables, each shell test `scripts/tests/*.sh` runs with `bash` from the repository's root (plan of
//! 001: the tests of `scripts/` are Bash without dependencies).
//!
//! `--target linux-x64|linux-arm64` and `--musl` choose the target (002 FR-005), and `--reactor-backend <name>` runs
//! every executable with a `HOME` whose `.config/engine/engine.conf` selects that reactor backend, the file the
//! engine's application template reads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::gates::{INHERITED_BUILD_ENV, Shell, Step};
use crate::json::{self, Value};
use crate::{ctx, manifest};

/// The reactor backends of the engine, by the name its `--reactor-backend` option takes.
pub const REACTOR_BACKENDS: [&str; 3] = ["io_uring", "epoll", "linux-aio"];

/// The options of `cargo xtask test`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Arguments for `cargo test` after `--workspace`: the target, then what followed `--`.
    pub cargo_args: Vec<String>,
    /// The reactor backend the executables run with, if one was named.
    pub backend: Option<String>,
}

/// Reads `[--target linux-x64|linux-arm64] [--musl] [--reactor-backend <name>] [-- <cargo test options>]`.
///
/// # Errors
///
/// The usage message for an unknown option, target or backend, or an option without its value.
pub fn options(args: &[String]) -> Result<Options, String> {
    let usage = "test takes [--target linux-x64|linux-arm64] [--musl] [--reactor-backend io_uring|epoll|linux-aio] \
                 [-- <cargo test options>]";
    let (own, passed) = match args.iter().position(|a| a == "--") {
        Some(at) => (&args[..at], &args[at + 1..]),
        None => (args, &[][..]),
    };
    let (mut target, mut musl, mut backend) = (None, false, None);
    let mut words = own.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--target" => {
                let name = words.next().ok_or(usage)?;
                target = Some(
                    rt_names::Target::from_name(name)
                        .ok_or_else(|| format!("unknown target `{name}`: use linux-x64 or linux-arm64"))?,
                );
            }
            "--musl" => musl = true,
            "--reactor-backend" => {
                let name = words.next().ok_or(usage)?;
                if !REACTOR_BACKENDS.contains(&name.as_str()) {
                    return Err(format!("unknown reactor backend `{name}`: use {}", REACTOR_BACKENDS.join(", ")));
                }
                backend = Some(name.clone());
            }
            _ => return Err(usage.to_owned()),
        }
    }
    let host = if cfg!(target_arch = "x86_64") { rt_names::LINUX_X64 } else { rt_names::LINUX_ARM64 };
    let triple = match (target, musl) {
        (Some(t), false) => Some(t.gnu_triple),
        (t, true) => Some(t.unwrap_or(host).musl_triple),
        (None, false) => None,
    };
    let mut cargo_args: Vec<String> = triple.map(|t| vec!["--target".to_owned(), t.to_owned()]).unwrap_or_default();
    cargo_args.extend(passed.iter().cloned());
    Ok(Options { cargo_args, backend })
}

/// Creates `target/xtask/home-<backend>` under `root` with the engine configuration that selects `backend`, and
/// returns it.
///
/// # Errors
///
/// The I/O error of creating the folder or writing the file.
pub fn backend_home(root: &Path, backend: &str) -> Result<PathBuf, String> {
    let home = root.join("target/xtask").join(format!("home-{backend}"));
    let conf = home.join(".config/engine");
    ctx(std::fs::create_dir_all(&conf), "test: cannot create the backend's home")?;
    ctx(
        std::fs::write(conf.join("engine.conf"), format!("reactor-backend = {backend}\n")),
        "test: cannot write engine.conf",
    )?;
    Ok(home)
}

/// A test executable from cargo's build messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Executable {
    /// Folder of the crate's `Cargo.toml`.
    pub dir: PathBuf,
    /// Name of the test target.
    pub name: String,
    /// Path of the built executable.
    pub path: PathBuf,
}

/// The test executables named in `cargo test --no-run --message-format=json` output.
#[must_use]
pub fn executables(cargo_json: &str) -> Vec<Executable> {
    let mut out = Vec::new();
    for message in cargo_json.lines().filter_map(|line| json::parse(line).ok()) {
        let is_test = message.get("profile").and_then(|p| p.get("test")) == Some(&Value::Bool(true));
        let path = message.get("executable").and_then(Value::as_str);
        let manifest = message.get("manifest_path").and_then(Value::as_str);
        let name = message.get("target").and_then(|t| t.get("name")).and_then(Value::as_str);
        if let (true, Some(path), Some(manifest), Some(name)) = (is_test, path, manifest, name) {
            let dir = Path::new(manifest).parent().unwrap_or(Path::new(".")).to_path_buf();
            out.push(Executable { dir, name: name.to_owned(), path: PathBuf::from(path) });
        }
    }
    out
}

/// The drivers of `[package.metadata.rt.test-drivers]` in a crate's `Cargo.toml`, by test name.
#[must_use]
pub fn drivers(cargo_toml: &str) -> BTreeMap<String, Vec<String>> {
    manifest::entries(cargo_toml)
        .into_iter()
        .filter(|entry| entry.section == "package.metadata.rt.test-drivers")
        .filter_map(|entry| {
            let words = json::parse(&entry.value).ok()?;
            let words: Vec<String> = words.as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
            Some((entry.key, words))
        })
        .collect()
}

/// The step that runs `exe`: on Linux through its driver, with `{bin}` replaced; otherwise, or without a
/// driver, the executable itself.
#[must_use]
pub fn step(exe: &Executable, drivers: &BTreeMap<String, Vec<String>>, on_linux: bool) -> Step {
    let bin = exe.path.display().to_string();
    let driver = drivers.get(&exe.name).filter(|_| on_linux);
    match driver.and_then(|words| words.split_first()) {
        Some((program, args)) => {
            let mut step = Step::new(program, &[], &exe.dir);
            step.args = args.iter().map(|a| a.replace("{bin}", &bin)).collect();
            step
        }
        None => Step::new(&bin, &[], &exe.dir),
    }
}

/// The arguments of the `cargo test` that builds the test executables: `--workspace` unless `cargo_args` names a
/// package (cargo ignores `-p` next to `--workspace` and builds every member), then `cargo_args`.
#[must_use]
pub fn cargo_test_args(cargo_args: &[String]) -> Vec<String> {
    let names_a_package = cargo_args.iter().any(|a| a == "-p" || a == "--package" || a.starts_with("--package="));
    let mut args = vec!["test".to_owned()];
    if !names_a_package {
        args.push("--workspace".to_owned());
    }
    args.extend(cargo_args.iter().cloned());
    args.extend(["--no-run".to_owned(), "--message-format=json".to_owned()]);
    args
}

/// The shell tests `scripts/tests/*.sh` of `root`, as paths from `root`, in name order.
///
/// # Errors
///
/// The I/O error of reading the folder, when it exists.
pub fn shell_tests(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join("scripts/tests");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut names: Vec<String> = ctx(std::fs::read_dir(&dir), "test: cannot read scripts/tests")?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sh"))
        .filter_map(|path| path.file_name().map(|name| format!("scripts/tests/{}", name.to_string_lossy())))
        .collect();
    names.sort();
    Ok(names)
}

/// Builds the tests of the workspace (with `cargo_args` after `--workspace`) and runs every executable, with `HOME`
/// set to `home` when one is given.
///
/// # Errors
///
/// When the build fails, or with the names of the executables that failed.
pub fn run(root: &Path, shell: &mut dyn Shell, cargo_args: &[String], home: Option<&Path>) -> Result<(), String> {
    let mut build = Command::new("cargo");
    for name in INHERITED_BUILD_ENV {
        build.env_remove(name);
    }
    build.current_dir(root).args(cargo_test_args(cargo_args));
    let out = ctx(build.output(), "test: cannot run cargo")?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout);
        let errors: Vec<&str> = text.lines().filter(|l| l.contains("\"level\":\"error\"")).take(5).collect();
        return Err(format!("test: the tests did not build: {}", errors.join("\n")));
    }
    let mut failed = Vec::new();
    for exe in executables(&String::from_utf8_lossy(&out.stdout)) {
        let toml = std::fs::read_to_string(exe.dir.join("Cargo.toml")).unwrap_or_default();
        let mut step = step(&exe, &drivers(&toml), cfg!(target_os = "linux"));
        if let Some(home) = home {
            step.env.push(("HOME".to_owned(), home.display().to_string()));
        }
        if !shell.run(&step)? {
            failed.push(exe.name);
        }
    }
    for script in shell_tests(root)? {
        if !shell.run(&Step::new("bash", &[&script], root))? {
            failed.push(script);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("test: failed: {}", failed.join(", "))) }
}

#[cfg(test)]
mod tests {
    use super::{
        Executable, Options, REACTOR_BACKENDS, backend_home, cargo_test_args, drivers, executables, options, step,
    };
    use std::path::{Path, PathBuf};

    #[test]
    fn reads_executables_and_drivers_and_builds_steps() {
        let json = r#"{"profile":{"test":true},"executable":"/t/a-1","manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"a"}}
{"profile":{"test":false},"executable":"/t/b","manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"b"}}
{"profile":{"test":true},"executable":null,"manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"c"}}
not json"#;
        let exes = executables(json);
        assert_eq!(
            exes,
            [Executable { dir: PathBuf::from("/r/crates/a"), name: "a".into(), path: PathBuf::from("/t/a-1") }]
        );
        let toml = "[package]\nname = \"a\"\n\n[package.metadata.rt.test-drivers]\na = [\"python3\", \"d.py\", \"--bin\", \"{bin}\"]\nbad = nope\n";
        let found = drivers(toml);
        assert_eq!(found.len(), 1);
        assert_eq!(step(&exes[0], &found, true).line(), "python3 d.py --bin /t/a-1");
        assert_eq!(step(&exes[0], &std::collections::BTreeMap::new(), true).line(), "/t/a-1");
        // Off Linux a driven program is empty, like every Linux-only test: it runs by itself.
        assert_eq!(step(&exes[0], &found, false).line(), "/t/a-1");
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn reads_the_target_the_libc_and_the_backend() {
        assert_eq!(options(&[]), Ok(Options { cargo_args: vec![], backend: None }));
        assert_eq!(
            options(&words("--target linux-arm64 --musl --reactor-backend epoll -- -p rt-engine")),
            Ok(Options {
                cargo_args: words("--target aarch64-unknown-linux-musl -p rt-engine"),
                backend: Some("epoll".into())
            })
        );
        assert_eq!(
            options(&words("--reactor-backend linux-aio --target linux-x64")).map(|o| o.cargo_args),
            Ok(words("--target x86_64-unknown-linux-gnu"))
        );
        // --musl alone names the musl target of the host.
        let host =
            if cfg!(target_arch = "x86_64") { "x86_64-unknown-linux-musl" } else { "aarch64-unknown-linux-musl" };
        assert_eq!(options(&words("--musl")).map(|o| o.cargo_args), Ok(words(&format!("--target {host}"))));
        for bad in ["--target linux-ppc", "--reactor-backend carrier-pigeon", "--target", "--reactor-backend", "--what"]
        {
            assert!(options(&words(bad)).is_err(), "{bad}");
        }
        assert_eq!(REACTOR_BACKENDS, ["io_uring", "epoll", "linux-aio"]);
    }

    #[test]
    fn a_backend_gets_its_own_home_with_its_engine_configuration() {
        let root = std::env::temp_dir().join(format!("rt-backend-home-{}", std::process::id()));
        let home = backend_home(&root, "epoll").expect("home");
        assert_eq!(home, root.join("target/xtask/home-epoll"));
        let conf = std::fs::read_to_string(home.join(".config/engine/engine.conf")).expect("conf");
        assert_eq!(conf, "reactor-backend = epoll\n");
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert!(backend_home(Path::new("/dev/null/x"), "epoll").is_err());
    }

    #[test]
    fn a_step_carries_its_home() {
        let exe = Executable { dir: PathBuf::from("/r"), name: "a".into(), path: PathBuf::from("/t/a") };
        let mut s = step(&exe, &std::collections::BTreeMap::new(), true);
        s.env.push(("HOME".into(), "/h".into()));
        assert_eq!(s.line(), "HOME=/h /t/a");
    }

    #[test]
    fn a_named_package_replaces_the_workspace() {
        assert_eq!(cargo_test_args(&[]), words("test --workspace --no-run --message-format=json"));
        assert_eq!(
            cargo_test_args(&words("--target x -p rt-engine")),
            words("test --target x -p rt-engine --no-run --message-format=json")
        );
        assert_eq!(
            cargo_test_args(&words("--package=xtask")),
            words("test --package=xtask --no-run --message-format=json")
        );
    }
}
