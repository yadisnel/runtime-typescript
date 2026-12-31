//! `cargo xtask toolchain`: the archive that a person installs (`contracts/api-distribution.md`, "toolchain
//! archive"), with its manifest. The same commit gives the same bytes: the paths of the machine that builds are taken out,
//! and the files go in order, without their owner nor their time.

use std::path::{Path, PathBuf};

use rt_names::{CLI, TARGETS, Target};
use rt_pkg::archive::Files;
use rt_pkg::release::{MANIFEST, Manifest, archive_name, pack};

use crate::ctx;
use crate::gates::{Shell, Step};

/// Where the archives go, from the root of the repository.
pub const FOLDER: &str = "dist/toolchain";
/// The objects and the libraries of musl that the Rust toolchain has.
const MUSL_FILES: [&str; 5] = ["rcrt1.o", "crti.o", "crtn.o", "libc.a", "libunwind.a"];
/// The library that `rt-start` builds, and its name in the archive.
const RUNTIME: (&str, &str) = ("librt_start.a", "librt_runtime.a");
/// The same code as bitcode, which a release build optimizes with the program.
const BITCODE: &str = "librt_runtime.bc";
/// How the name starts of the library of `rustc` that writes the profile of a program, and its name in the archive.
const PROFILE: (&str, &str) = ("libprofiler_builtins-", "librt_profile.a");
/// The crates that a Rust crate of a project uses, each one in its folder of `crates/`.
const CRATES: [&str; 3] = ["rt-native", "rt-export", "rt-export-syn"];
/// The manifest of their workspace in an installed toolchain.
const CRATES_MANIFEST: &str = "crates/rt-native/toolchain.toml";
/// The program of LLVM that reads the profiles.
const PROFDATA: &str = "llvm-profdata";
/// The variable of `rtc-llvm-sys` with the folder of the static LLVM.
pub const LLVM: &str = "RT_LLVM_DIR";
/// The variable that `crates/rt-cli/src/record.rs` reads when it is compiled.
pub const COMMIT: &str = "RT_COMMIT";

/// Where the parts of an archive are built and found.
#[derive(Clone, Debug)]
pub struct Place {
    /// The root of the repository.
    pub root: PathBuf,
    /// The folder where cargo builds.
    pub target: PathBuf,
    /// What `rustc --print sysroot` says.
    pub sysroot: PathBuf,
    /// Where cargo keeps its own files.
    pub cargo_home: PathBuf,
    /// Where `scripts/build-llvm.sh` leaves LLVM.
    pub llvm: PathBuf,
    /// The commit that is built, when no file differs from it.
    pub commit: Option<String>,
}

/// The two builds of the runtime for a target: the folder of the archive and the triple of Rust.
fn runtimes(target: Target) -> [(String, &'static str); 2] {
    [("musl", target.musl_triple), ("gnu", target.gnu_triple)]
        .map(|(libc, triple)| (format!("lib/rt/{}-{libc}", target.name), triple))
}

/// The build of the LLVM that `rt` has inside, when nobody has made it: it takes long, and its sources are pinned.
fn llvm(place: &Place, host: Target) -> Option<Step> {
    let is_there = place.llvm.join("bin").join(PROFDATA).is_file();
    // As the C compilers write a triple.
    let triple = host.musl_triple.replace("-unknown-", "-");
    let folder = place.llvm.display().to_string();
    (!is_there).then(|| Step::new("scripts/build-llvm.sh", &[&folder, &triple], &place.root))
}

/// The builds that an archive needs: `rt` for its host, which runs on any distribution, and the runtime for each target.
#[must_use]
pub fn steps(place: &Place, host: Target) -> Vec<Step> {
    let map = |from: &Path, to: &str| format!("--remap-path-prefix={}={to}", from.display());
    // The last one that matches a path is the one that counts, and the folder of cargo may be in the repository.
    let flags = [map(&place.root, "/rt"), map(&place.cargo_home, "/cargo"), map(&place.sysroot, "/rust")].join("\x1f");
    let step = |command: &str, arguments: &[&str]| {
        let mut step = Step::new("cargo", &[command, "--locked"], &place.root);
        step.args.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        step.args.extend(["--target-dir".to_owned(), place.target.display().to_string()]);
        let variables = [
            ("CARGO_ENCODED_RUSTFLAGS", flags.as_str()),
            ("CARGO_PROFILE_TOOLCHAIN_STRIP", "symbols"),
            ("SOURCE_DATE_EPOCH", "0"),
        ];
        step.env.extend(variables.map(|(name, value)| (name.to_owned(), value.to_owned())));
        step
    };
    let mut program = step("build", &["--profile", "toolchain", "--package", "rt-cli", "--target", host.musl_triple]);
    // LLVM is C++, and the library of the system for it is not over musl.
    program
        .env
        .extend([(LLVM.to_owned(), place.llvm.display().to_string()), ("RT_LLVM_CXX".to_owned(), "c++".to_owned())]);
    // The toolchains of a commit, one for each machine, compile the same: the code of a package that the registry
    // compiled with one is for all.
    program.env.extend(place.commit.iter().map(|commit| (COMMIT.to_owned(), commit.clone())));
    let triples = TARGETS.iter().flat_map(|target| [target.musl_triple, target.gnu_triple]);
    let runtimes = triples.map(|triple| {
        let mut step = step("rustc", &["--release", "--package", "rt-start", "--target", triple]);
        // The code of the library, once its crates are optimized as one.
        let bitcode = place.target.join(triple).join("release").join(BITCODE);
        step.args.extend(["--".to_owned(), format!("--emit=llvm-bc={}", bitcode.display())]);
        step
    });
    llvm(place, host).into_iter().chain([program]).chain(runtimes).collect()
}

/// The library of `rustc` that writes the profile of a program for `triple`.
fn profile(place: &Place, triple: &str) -> Result<PathBuf, String> {
    let folder = place.sysroot.join("lib/rustlib").join(triple).join("lib");
    let is_it = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with(PROFILE.0) && name.ends_with(".rlib")
    };
    let found = ctx(std::fs::read_dir(&folder), folder.display())?.flatten().map(|file| file.path()).find(is_it);
    found.ok_or_else(|| format!("{}: there is no {}*.rlib", folder.display(), PROFILE.0))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    ctx(std::fs::read(path), path.display())
}

/// Adds the files of a folder of the repository.
fn add_folder(files: &mut Files, from: &Path, to: &str) -> Result<(), String> {
    for path in ctx(crate::check_deps::files(from), from.display())? {
        let name = path.strip_prefix(from).map(|path| path.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        // The notes for who changes the library, and what the system leaves in a folder.
        if name.ends_with("CLAUDE.md") || name.split('/').any(|part| part.starts_with('.')) {
            continue;
        }
        files.insert(format!("{to}/{name}"), read(&path)?);
    }
    Ok(())
}

/// The licenses of what the archive has: the one of rt, and those of each crate that brings its own.
fn add_licenses(files: &mut Files, root: &Path) -> Result<(), String> {
    files.insert("LICENSE".to_owned(), read(&root.join("LICENSE"))?);
    let crates = root.join("crates");
    for path in ctx(crate::check_deps::files(&crates), crates.display())? {
        let name = path.strip_prefix(&crates).map(|path| path.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let Some((owner, file)) = name.split_once('/') else { continue };
        if !file.contains('/') && (file.starts_with("LICENSE") || file.starts_with("NOTICE")) {
            files.insert(format!("licenses/{owner}/{file}"), read(&path)?);
        }
    }
    add_folder(files, &root.join("crates/rtc-link/licenses"), "licenses/rust")
}

/// The files of the archive for a host, once their parts are built.
///
/// # Errors
///
/// Which one cannot be read.
pub fn collect(place: &Place, host: Target) -> Result<Files, String> {
    let mut files = Files::new();
    let program = place.target.join(host.musl_triple).join("toolchain").join(CLI);
    files.insert(format!("bin/{CLI}"), read(&program)?);
    files.insert(format!("bin/{PROFDATA}"), read(&place.llvm.join("bin").join(PROFDATA))?);
    for target in TARGETS {
        for (folder, triple) in runtimes(*target) {
            let built = place.target.join(triple).join("release").join(RUNTIME.0);
            files.insert(format!("{folder}/{}", RUNTIME.1), read(&built)?);
            files.insert(format!("{folder}/{BITCODE}"), read(&built.with_file_name(BITCODE))?);
            files.insert(format!("{folder}/{}", PROFILE.1), read(&profile(place, triple)?)?);
        }
        let musl = place.sysroot.join("lib/rustlib").join(target.musl_triple).join("lib/self-contained");
        for file in MUSL_FILES {
            files.insert(format!("sysroot/musl-{}/lib/{file}", target.name), read(&musl.join(file))?);
        }
    }
    add_folder(&mut files, &place.root.join("std"), "std")?;
    add_folder(&mut files, &place.root.join("toolchain/debug"), "debug")?;
    for name in CRATES {
        let folder = format!("crates/{name}");
        add_folder(&mut files, &place.root.join(&folder), &folder)?;
    }
    files.insert("crates/Cargo.toml".to_owned(), read(&place.root.join(CRATES_MANIFEST))?);
    add_licenses(&mut files, &place.root)?;
    Ok(files)
}

/// Builds the archive of a host and writes it with its manifest, which nobody has signed, in `folder`.
///
/// # Errors
///
/// When a part does not build, or a file cannot be read or written.
pub fn build(
    shell: &mut dyn Shell,
    place: &Place,
    folder: &Path,
    (version, date): (&str, &str),
    host: Target,
) -> Result<PathBuf, String> {
    crate::gates::run_all(shell, &steps(place, host))?;
    let (bytes, archive) = pack(&archive_name(version, host.name), &collect(place, host)?)?;
    ctx(std::fs::create_dir_all(folder), folder.display())?;
    let path = folder.join(&archive.name);
    ctx(std::fs::write(&path, bytes), path.display())?;
    let manifest =
        Manifest { version: version.to_owned(), date: date.to_owned(), key: String::new(), archives: vec![archive] };
    let list = folder.join(MANIFEST);
    ctx(std::fs::write(&list, manifest.text()), list.display())?;
    Ok(path)
}
