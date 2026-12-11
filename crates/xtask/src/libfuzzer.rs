//! libFuzzer built from `compiler-rt/lib/fuzzer` of the pinned LLVM sources (001 FR-023), so fuzzing needs no nightly
//! flag and no third-party crate.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::check_deps::files;
use crate::ctx;

/// The LLVM release whose sources are pinned as `llvm-project` in `scripts/fetch-pinned.sh`.
pub const LLVM: &str = "22.1.8";

fn run(command: &mut Command, what: &str) -> Result<(), String> {
    let out = ctx(command.output(), format!("libfuzzer: cannot run {what}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("libfuzzer: {what} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// The libraries to link after libFuzzer on this host: its C++ standard library and, on Linux, the libraries that
/// g++ code expects by default (math, libgcc for the arm64 atomics, libc for `atexit`), because rustc links with
/// `-nodefaultlibs` and the linker resolves symbols in command-line order.
#[must_use]
pub fn link_libs() -> &'static [&'static str] {
    if cfg!(target_os = "macos") { &["-lc++"] } else { &["-lstdc++", "-lm", "-lgcc", "-lc"] }
}

/// Builds `libFuzzer.a` into `cache` unless it is there, fetching the pinned sources with `scripts/fetch-pinned.sh`
/// of `repo` into `repo/target/pinned` (kept between builds); returns its path.
///
/// # Errors
///
/// When the download, the extraction, a compilation or the archive step fails.
pub fn ensure(repo: &Path, cache: &Path) -> Result<PathBuf, String> {
    let archive = cache.join("libFuzzer.a");
    if archive.is_file() {
        return Ok(archive);
    }
    let sources = cache.join("src");
    let dir = format!("llvm-project-{LLVM}.src/compiler-rt/lib/fuzzer");
    if !sources.join(&dir).is_dir() {
        let script = repo.join("scripts/fetch-pinned.sh");
        let fetch = ctx(
            Command::new("bash").arg(&script).arg("llvm-project").arg(repo.join("target/pinned")).output(),
            "libfuzzer: fetch",
        )?;
        if !fetch.status.success() {
            return Err(format!("libfuzzer: fetch failed: {}", String::from_utf8_lossy(&fetch.stderr).trim()));
        }
        let tarball = String::from_utf8_lossy(&fetch.stdout).trim().to_owned();
        ctx(std::fs::create_dir_all(&sources), "libfuzzer")?;
        run(Command::new("tar").arg("-xJf").arg(&tarball).arg("-C").arg(&sources).arg(&dir), "tar")?;
    }
    let objects = cache.join("obj");
    ctx(std::fs::create_dir_all(&objects), "libfuzzer")?;
    let mut built = Vec::new();
    let top = sources.join(&dir);
    for source in ctx(files(&top), "libfuzzer")? {
        let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let is_cpp = source.extension().is_some_and(|ext| ext == "cpp");
        if source.parent() != Some(top.as_path()) || !(name.starts_with("Fuzzer") && is_cpp) {
            continue;
        }
        let object = objects.join(source.with_extension("o").file_name().unwrap_or_default());
        run(Command::new("c++").args(["-std=c++17", "-O2", "-fPIC", "-c"]).arg(&source).arg("-o").arg(&object), &name)?;
        built.push(object);
    }
    run(Command::new("ar").arg("rcs").arg(&archive).args(&built), "ar")?;
    Ok(archive)
}
