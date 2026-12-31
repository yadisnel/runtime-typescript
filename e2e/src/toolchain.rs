//! The toolchain that a person installs: `bin/rt`, `std/`, the runtime and the C library.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Mutex, PoisonError};
use std::{env, fs};

use rt_names::{CLI, LINUX_ARM64, LINUX_X64, Target};

/// The objects of musl that a static executable starts and ends with, and its libraries.
const MUSL_FILES: [&str; 5] = ["rcrt1.o", "crti.o", "crtn.o", "libc.a", "libunwind.a"];

/// The crates that a Rust crate of a project uses.
const CRATES: [&str; 3] = ["rt-native", "rt-export", "rt-export-syn"];

/// An installed toolchain.
#[derive(Debug)]
pub struct Toolchain {
    /// Where its parts are built.
    parts: PathBuf,
    folder: PathBuf,
}

/// The target of this machine.
#[must_use]
pub fn target() -> Target {
    if cfg!(target_arch = "x86_64") { LINUX_X64 } else { LINUX_ARM64 }
}

/// The root of the repository.
#[must_use]
pub fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// Runs `command`, which must end well.
///
/// # Panics
///
/// When it does not start, or does not end with 0.
pub fn done(command: &mut Command) -> Output {
    let output = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    let text = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    assert!(output.status.success(), "{command:?}: {}\n{}{}", output.status, text[0], text[1]);
    output
}

fn copy(from: &Path, to: &Path) {
    let folder = to.parent().expect("a file in a folder");
    fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    // In its place at once: a program that is running keeps its file, which nobody may write.
    let part = to.with_file_name(format!("{}.part", to.file_name().expect("a name").to_string_lossy()));
    fs::copy(from, &part)
        .and_then(|_| fs::rename(&part, to))
        .unwrap_or_else(|error| panic!("{} -> {}: {error}", from.display(), to.display()));
}

/// Copies the folder `from`, with what it has, to `to`.
///
/// # Panics
///
/// When a file cannot be copied.
pub fn copy_folder(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap_or_else(|error| panic!("{}: {error}", from.display())) {
        let path = entry.expect("an entry").path();
        let name = to.join(path.file_name().expect("a name"));
        if path.is_dir() { copy_folder(&path, &name) } else { copy(&path, &name) }
    }
}

/// The turn of who writes in `folder`: the tests of a file run at once, and two of them may ask for the same program.
fn turn_of(folder: &Path) -> &'static Mutex<()> {
    static TURNS: Mutex<BTreeMap<PathBuf, &'static Mutex<()>>> = Mutex::new(BTreeMap::new());
    // Nothing panics with the map half changed.
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    turns.entry(folder.to_path_buf()).or_insert_with(|| Box::leak(Box::default()))
}

/// The folder that cargo gives to all the tests, `target/tmp`, which has `folder`; `folder` itself outside of it.
fn shared(folder: &Path) -> &Path {
    folder.ancestors().find(|at| at.ends_with("tmp")).unwrap_or(folder)
}

impl Toolchain {
    /// Builds the parts of this repository and puts them in their places in `folder`. All the tests build them in one
    /// folder, where cargo makes them once.
    ///
    /// # Panics
    ///
    /// When a part does not build.
    #[must_use]
    pub fn install(folder: &Path) -> Self {
        let toolchain = Self { parts: shared(folder).join("parts"), folder: folder.join("toolchain") };
        // Who had the turn and failed says so itself.
        let _turn = turn_of(&toolchain.folder).lock().unwrap_or_else(PoisonError::into_inner);
        toolchain.cargo("build", &["--package", "rt-cli"], &[]);
        copy(&toolchain.parts.join("release").join(CLI), &toolchain.folder.join("bin").join(CLI));
        copy_folder(&root().join("std"), &toolchain.folder.join("std"));
        copy_folder(&root().join("toolchain/debug"), &toolchain.folder.join("debug"));
        let (crates, own) = (root().join("crates"), toolchain.folder.join("crates"));
        for name in CRATES {
            copy_folder(&crates.join(name), &own.join(name));
        }
        copy(&crates.join("rt-native/toolchain.toml"), &own.join("Cargo.toml"));
        toolchain.add(target());
        toolchain
    }

    /// Builds the runtime for `target` and puts it in its place with the C library, so that `rt build --target` links
    /// for it.
    ///
    /// # Panics
    ///
    /// When it does not build.
    pub fn add(&self, target: Target) {
        let (name, musl) = (target.name, target.musl_triple);
        let built = self.parts.join(musl).join("release");
        let bitcode = built.join("librt_runtime.bc");
        let emit = format!("--emit=llvm-bc={}", bitcode.display());
        self.cargo("rustc", &["--package", "rt-start", "--target", musl], &["--", &emit]);
        let libraries = self.folder.join(format!("lib/rt/{name}-musl"));
        copy(&built.join("librt_start.a"), &libraries.join("librt_runtime.a"));
        copy(&bitcode, &libraries.join("librt_runtime.bc"));
        let sysroot = done(Command::new("rustc").args(["--print", "sysroot"]).current_dir(root())).stdout;
        let sysroot = PathBuf::from(String::from_utf8(sysroot).expect("a path").trim());
        let profile = fs::read_dir(sysroot.join("lib/rustlib").join(musl).join("lib")).expect("the libraries of Rust");
        let is_it = |path: &PathBuf| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with("libprofiler_builtins-") && name.ends_with(".rlib")
            })
        };
        let profile =
            profile.map(|file| file.expect("a file").path()).find(is_it).expect("the runtime of the profiles");
        copy(&profile, &libraries.join("librt_profile.a"));
        for file in MUSL_FILES {
            let from = sysroot.join("lib/rustlib").join(musl).join("lib/self-contained").join(file);
            copy(&from, &self.folder.join(format!("sysroot/musl-{name}/lib/{file}")));
        }
    }

    /// A copy of it in `folder`, with an empty cache.
    ///
    /// # Panics
    ///
    /// When a file cannot be copied.
    #[must_use]
    pub fn copied(&self, folder: &Path) -> Self {
        for part in ["bin", "std", "lib", "sysroot", "crates"] {
            copy_folder(&self.folder.join(part), &folder.join(part));
        }
        Self { parts: self.parts.clone(), folder: folder.to_path_buf() }
    }

    /// Runs `cargo` with `command`; `last` goes after everything else.
    fn cargo(&self, command: &str, arguments: &[&str], last: &[&str]) {
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let mut run = Command::new(cargo);
        run.args([command, "--release"]).args(arguments).arg("--target-dir").arg(&self.parts).args(last);
        done(run.current_dir(root()));
    }

    /// The program of the command line.
    #[must_use]
    pub fn program_path(&self) -> PathBuf {
        self.folder.join("bin").join(CLI)
    }

    /// The command line, with a cache of its own.
    #[must_use]
    pub fn rt(&self) -> Command {
        let mut command = Command::new(self.program_path());
        command.env("XDG_CACHE_HOME", self.folder.join("cache"));
        command
    }

    /// Builds a copy of `examples/<name>` in `folder` and gives its executable.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn example(&self, name: &str, folder: &Path) -> PathBuf {
        self.example_with(name, folder, &[])
    }

    /// Does what [`Self::example`] does, with `options` for `rt build`.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn example_with(&self, name: &str, folder: &Path, options: &[&str]) -> PathBuf {
        self.project(&root().join("examples"), name, folder, options, "")
    }

    /// Does what [`Self::example`] does, with `settings` at the end of its `rt.toml`.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn example_set(&self, name: &str, folder: &Path, settings: &str) -> PathBuf {
        self.project(&root().join("examples"), name, folder, &[], settings)
    }

    /// Builds a copy of `e2e/programs/<name>` in `folder` and gives its executable.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn program(&self, name: &str, folder: &Path) -> PathBuf {
        self.program_with(name, folder, &[])
    }

    /// Does what [`Self::program`] does, with `options` for `rt build`.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn program_with(&self, name: &str, folder: &Path, options: &[&str]) -> PathBuf {
        self.project(&root().join("e2e/programs"), name, folder, options, "")
    }

    /// Does what [`Self::program`] does, with `settings` at the end of its `rt.toml`.
    ///
    /// # Panics
    ///
    /// When it does not build.
    #[must_use]
    pub fn program_set(&self, name: &str, folder: &Path, settings: &str) -> PathBuf {
        self.project(&root().join("e2e/programs"), name, folder, &[], settings)
    }

    fn project(&self, from: &Path, name: &str, folder: &Path, options: &[&str], settings: &str) -> PathBuf {
        let project = folder.join(name);
        // As in `install`.
        let _turn = turn_of(&project).lock().unwrap_or_else(PoisonError::into_inner);
        copy_folder(&from.join(name), &project);
        let manifest = project.join("rt.toml");
        let own = fs::read_to_string(&manifest).expect("the manifest");
        fs::write(&manifest, own + settings).expect("the manifest");
        done(self.rt().arg("build").args(options).current_dir(&project));
        project.join("dist").join(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_are_in_the_folder_of_all_the_tests() {
        assert_eq!(shared(Path::new("/t/tmp")), Path::new("/t/tmp"));
        assert_eq!(shared(Path::new("/t/tmp/islands/one")), Path::new("/t/tmp"));
        assert_eq!(shared(Path::new("/other/place")), Path::new("/other/place"));
    }

    #[test]
    fn a_folder_has_one_turn_and_two_folders_have_two() {
        let [one, other] = [Path::new("/t/one"), Path::new("/t/other")];
        assert!(std::ptr::eq(turn_of(one), turn_of(one)));
        let _turn = turn_of(one).lock().expect("nobody has it");
        assert!(turn_of(one).try_lock().is_err());
        assert!(turn_of(other).try_lock().is_ok());
    }
}
