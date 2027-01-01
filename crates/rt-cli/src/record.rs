//! The records of the last build and of the last link, which tell that another one would do the same.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rt_abi::ABI_VERSION;
use rt_names::LOCK_FILE;
use rt_project::disk::Disk;
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::trace::Trace;
use rtc_cache::{Found, Inputs, Key, Kind, Store};
use rtc_codegen_common::backend::{Backend as _, BuildMode};
use rtc_codegen_cranelift::Cranelift;
use rtc_link::dist::Dist;

use crate::build::{Settings, file_name};

/// A file as a build left it or read it: its size and when it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    path: String,
    bytes: u64,
    /// Nanoseconds since 1970.
    changed: u128,
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let about = fs::metadata(path).ok()?;
        let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        Some(Self { path: path.to_str()?.to_owned(), bytes: about.len(), changed })
    }

    fn line(&self) -> String {
        format!("{} {} {}", self.bytes, self.changed, self.path)
    }

    fn read(line: &str) -> Option<Self> {
        let mut parts = line.splitn(3, ' ');
        let (bytes, changed) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some(Self { path: parts.next()?.to_owned(), bytes, changed })
    }
}

/// The files of a build as they are now, one in each line; nothing when one is not there.
fn stamps(files: &[PathBuf]) -> Option<String> {
    let lines: Option<Vec<String>> = files.iter().map(|path| Stamp::of(path).map(|stamp| stamp.line())).collect();
    lines.map(|lines| lines.join("\n"))
}

/// The files that [`stamps`] wrote, when none has changed.
fn same_files(stamps: &str) -> Option<Vec<PathBuf>> {
    let same = |line: &str| {
        let stamp = Stamp::read(line)?;
        let path = PathBuf::from(&stamp.path);
        (Stamp::of(&path)? == stamp).then_some(path)
    };
    stamps.lines().map(same).collect()
}

/// The program that builds: it holds the compiler, the linker and `std/lang`.
#[must_use]
pub fn program() -> PathBuf {
    std::env::current_exe().and_then(fs::canonicalize).unwrap_or_else(|_| toolchain())
}

/// The version of the toolchain, with what tells it from another one that may compile the same code to others.
#[must_use]
pub fn version() -> String {
    format!("{}{}", env!("CARGO_PKG_VERSION"), told_apart(option_env!("RT_COMMIT")))
}

/// The commit of a toolchain that `cargo xtask toolchain` built, the same for every machine: the registry compiles the
/// packages with one and the person has another. The size and the time of the program for a toolchain built by hand.
fn told_apart(commit: Option<&str>) -> String {
    let built_by_hand = || Stamp::of(&program()).map(|stamp| format!(" {} {}", stamp.bytes, stamp.changed));
    commit.map(|commit| format!(" {commit}")).or_else(built_by_hand).unwrap_or_default()
}

/// The record of a link: the same objects with the same descriptions give the same executable.
#[derive(Debug)]
pub struct LinkRecord<'a> {
    store: &'a Store,
    key: Key,
}

impl<'a> LinkRecord<'a> {
    /// The link of the objects with these hashes, where `described` says everything else that goes in the executable or decides its files.
    #[must_use]
    pub fn new(store: &'a Store, objects: &[[u8; 32]], described: &str) -> Self {
        let hashes = objects.concat();
        let inputs =
            Inputs { toolchain: env!("CARGO_PKG_VERSION"), abi: ABI_VERSION, module: &hashes, ..Inputs::default() };
        Self { store, key: Inputs { facts: described.as_bytes(), ..inputs }.key("link") }
    }

    /// The files that the link read and wrote, when they are as it left them.
    #[must_use]
    pub fn unchanged(&self) -> Option<Vec<PathBuf>> {
        let Found::Entry(bytes) = self.store.get(Kind::Build, &self.key) else { return None };
        same_files(std::str::from_utf8(&bytes).ok()?)
    }

    /// Keeps the files that the link read and wrote.
    pub fn keep(&self, files: &[PathBuf]) {
        if let Some(stamps) = stamps(files) {
            // The objects had the same problem, and the build has said so.
            let _ = self.store.put(Kind::Build, &self.key, stamps.as_bytes());
        }
    }
}

/// Where the record of the builds of a project with some options is.
#[derive(Debug)]
pub struct Records {
    store: Store,
    key: Key,
    /// The paths that a build writes in the folders that it lists.
    pub written: Vec<String>,
    executable: PathBuf,
}

impl Records {
    /// The records of the builds of `project` with `settings`.
    ///
    /// # Errors
    ///
    /// The manifest of a dependency that is wrong or missing.
    pub fn new(project: &Project, settings: &Settings) -> Result<Self, ProjectError> {
        let context = format!("{:?}", project.context()?);
        let manifest = format!("{:?}", project.manifest);
        let boundaries = format!("{:?}", project.boundaries()?);
        let lock = fs::read(project.root().join(LOCK_FILE)).unwrap_or_default();
        let out = settings.out.display().to_string();
        let debug = format!("{:?}", settings.debug);
        let llvm = format!("{:?}", settings.llvm.whole().map(|key| rt_blake3::hash(&key)));
        let processor = match settings.code.mode {
            BuildMode::Release => settings.llvm.processor(&settings.code),
            _ => Cranelift.processor(&settings.code),
        };
        let date = format!("{:?}", std::env::var_os("SOURCE_DATE_EPOCH"));
        let options = [
            ("target", settings.target.name),
            ("libc", settings.libc.name()),
            ("cpu", &settings.code.cpu),
            ("processor", &processor),
            ("mode", settings.code.mode.name()),
            ("llvm", &llvm),
            ("debug", &debug),
            ("out", &out),
            ("date", &date),
            ("cdn", settings.cdn.as_deref().unwrap_or_default()),
            ("kept", settings.kept.as_deref().unwrap_or_default()),
            ("context", &context),
            ("boundaries", &boundaries),
        ];
        let toolchain = env!("CARGO_PKG_VERSION");
        let module = manifest.as_bytes();
        let key = Inputs { toolchain, abi: ABI_VERSION, module, options: &options, facts: &lock, ..Inputs::default() };
        let written = [settings.out.clone(), project.folder.join(".rt")];
        Ok(Self {
            store: Store::new(settings.cache.clone()),
            key: key.key("build"),
            written: written.iter().filter_map(|path| path.to_str().map(str::to_owned)).collect(),
            executable: Dist::new(&settings.out, file_name(project)).executable(),
        })
    }

    /// The executable of the last build and its size, when nothing that the build read or wrote has changed.
    #[must_use]
    pub fn unchanged(&self) -> Option<(PathBuf, u64)> {
        let Found::Entry(bytes) = self.store.get(Kind::Build, &self.key) else { return None };
        let (length, rest) = bytes.split_first_chunk()?;
        let (stamps, trace) = rest.split_at_checked(usize::try_from(u64::from_le_bytes(*length)).ok()?)?;
        // What costs less goes first.
        same_files(std::str::from_utf8(stamps).ok()?)?;
        if !Trace::decode(trace)?.holds(&Disk, &self.written) {
            return None;
        }
        Some((self.executable.clone(), fs::metadata(&self.executable).ok()?.len()))
    }

    /// Keeps what a build that ended well asked, with the files it linked and wrote. Without the record the next one
    /// compiles again.
    pub fn keep(&self, trace: &Trace, files: &[PathBuf]) {
        let Some(stamps) = stamps(files).filter(|_| self.executable.is_file()) else { return };
        let bytes = [&(stamps.len() as u64).to_le_bytes(), stamps.as_bytes(), &trace.encode()].concat();
        // The objects had the same problem, and the build has said so.
        let _ = self.store.put(Kind::Build, &self.key, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::told_apart;

    #[test]
    fn the_programs_of_a_commit_are_the_same_toolchain() {
        assert_eq!(told_apart(Some("0a1b")), " 0a1b");
        assert_eq!(told_apart(None).split(' ').count(), 3, "the size and the time");
    }
}
