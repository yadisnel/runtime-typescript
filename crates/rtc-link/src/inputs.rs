//! The files a link reads, in the order of `contracts/link-command.md` (FR-002, FR-006).

use std::fmt;
use std::path::{Path, PathBuf};

use rt_names::Target;
use rtc_diag::{Code, Diagnostic};

/// The C library an executable uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Libc {
    /// musl, inside the executable.
    #[default]
    Musl,
    /// The glibc of the system where it runs.
    Gnu,
}

impl Libc {
    /// The name used by `--libc`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Musl => "musl",
            Self::Gnu => "gnu",
        }
    }
}

/// What a file is to the linker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An object, linked whole.
    Object,
    /// An archive, whose members are linked when something needs them.
    Archive,
    /// An object of the C library that starts or ends the executable.
    Crt,
    /// A shared library, needed when the program runs.
    Shared,
}

/// Why a file is in the link, for `rt build --verbose`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The C library starts and ends the program.
    Startup,
    /// A module of the application.
    Application,
    /// A module of `std/` that the program imports.
    StandardLibrary,
    /// The Rust part of a module of `std/` that the program imports.
    StandardLibraryNative,
    /// The sections that rt adds.
    Sections,
    /// A crate the program imports.
    Ffi,
    /// A C library that a crate asks for.
    FfiLibrary,
    /// The runtime.
    Runtime,
    /// What writes the profile of the program (052 FR-007).
    Profile,
    /// The unwinder.
    Unwinder,
    /// The C library.
    CLibrary,
}

impl Reason {
    const fn text(self) -> &'static str {
        match self {
            Self::Startup => "startup of the C library",
            Self::Application => "module of the application",
            Self::StandardLibrary => "module of the standard library",
            Self::StandardLibraryNative => "native part of the standard library",
            Self::Sections => "sections added by rt",
            Self::Ffi => "imported crate",
            Self::FfiLibrary => "C library of an imported crate",
            Self::Runtime => "runtime",
            Self::Profile => "runtime of the profiles",
            Self::Unwinder => "unwinder",
            Self::CLibrary => "C library",
        }
    }
}

/// The name of the object with the sections that rt adds, which is made in memory.
pub const SECTIONS: &str = "rt-sections.o";

/// A file of the link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    /// Where it is.
    pub path: PathBuf,
    /// What it is.
    pub kind: Kind,
    /// Why it is here.
    pub reason: Reason,
}

impl fmt::Display for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.path.display(), self.reason.text())
    }
}

/// An installed toolchain (058).
#[derive(Clone, Debug)]
pub struct Toolchain {
    root: PathBuf,
}

impl Toolchain {
    /// The toolchain in a folder.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The compiled runtime and standard library of a target.
    #[must_use]
    pub fn libraries(&self, target: Target, libc: Libc) -> PathBuf {
        self.root.join("lib").join(rt_names::PRODUCT).join(format!("{}-{}", target.name, libc.name()))
    }

    /// The musl of a target.
    #[must_use]
    pub fn musl(&self, target: Target) -> PathBuf {
        self.root.join("sysroot").join(format!("musl-{}", target.name)).join("lib")
    }
}

/// What a program links, besides what every program does.
#[derive(Clone, Debug, Default)]
pub struct Program {
    /// The objects of its modules, in the order of the build.
    pub application: Vec<PathBuf>,
    /// The modules of `std/` it imports: `http`, `sql`.
    pub std_modules: Vec<String>,
    /// The crates `rt-std-*` those modules use: `rt-std-http`.
    pub std_crates: Vec<String>,
    /// The static archives of the crates it imports (060).
    pub ffi: Vec<PathBuf>,
    /// The C libraries those crates ask for: `pq`.
    pub ffi_libraries: Vec<String>,
    /// The folders where the C libraries of the crates may be.
    pub ffi_search: Vec<PathBuf>,
    /// Whether it writes its profile when it ends.
    pub profile: bool,
}

/// The files of the link of `program`, in order. `system` is the root of the glibc system, `/` unless `rt doctor` found
/// another; musl does not read it.
///
/// # Errors
///
/// `build::target-missing` for each file the toolchain or the system lacks, `build::dynamic-lib` for each C library
/// without a static archive in a musl build.
pub fn inputs(
    toolchain: &Toolchain,
    target: Target,
    libc: Libc,
    program: &Program,
    system: &Path,
) -> Result<Vec<Input>, Vec<Diagnostic>> {
    let mut list = List { target, inputs: Vec::new(), errors: Vec::new() };
    let c = match libc {
        Libc::Musl => toolchain.musl(target),
        Libc::Gnu => glibc(system, target).unwrap_or_else(|| system.join("usr/lib")),
    };
    let libraries = toolchain.libraries(target, libc);
    if !list.has_target(&libraries, &c, libc) {
        return Err(list.errors);
    }
    let start = if libc == Libc::Musl { "rcrt1.o" } else { "Scrt1.o" };
    list.installed(c.join(start), Kind::Crt, Reason::Startup);
    list.installed(c.join("crti.o"), Kind::Crt, Reason::Startup);
    list.extend(&program.application, Kind::Object, Reason::Application);
    for module in &program.std_modules {
        let object = libraries.join("std").join(format!("{}.o", module.replace('/', "-")));
        list.installed(object, Kind::Object, Reason::StandardLibrary);
    }
    list.extend([&PathBuf::from(SECTIONS)], Kind::Object, Reason::Sections);
    for name in &program.std_crates {
        let archive = libraries.join(format!("lib{}.a", name.replace('-', "_")));
        list.installed(archive, Kind::Archive, Reason::StandardLibraryNative);
    }
    list.extend(&program.ffi, Kind::Archive, Reason::Ffi);
    for name in &program.ffi_libraries {
        list.c_library(name, program, &c, libc);
    }
    list.installed(libraries.join("librt_runtime.a"), Kind::Archive, Reason::Runtime);
    if program.profile {
        list.installed(libraries.join("librt_profile.a"), Kind::Archive, Reason::Profile);
    }
    match libc {
        Libc::Musl => {
            list.installed(c.join("libunwind.a"), Kind::Archive, Reason::Unwinder);
            list.installed(c.join("libc.a"), Kind::Archive, Reason::CLibrary);
        }
        Libc::Gnu => list.glibc(system, &c),
    }
    list.installed(c.join("crtn.o"), Kind::Crt, Reason::Startup);
    if list.errors.is_empty() { Ok(list.inputs) } else { Err(list.errors) }
}

/// The folder of the development files of glibc for a target, on Debian and its family or on the others.
#[must_use]
pub fn glibc(system: &Path, target: Target) -> Option<PathBuf> {
    let folders = [format!("usr/lib/{}", multiarch(target)), "usr/lib64".to_owned(), "usr/lib".to_owned()];
    folders.iter().map(|folder| system.join(folder)).find(|folder| folder.join("Scrt1.o").is_file())
}

/// `x86_64-linux-gnu`, the name Debian gives to the folder of an architecture.
fn multiarch(target: Target) -> String {
    target.gnu_triple.replace("-unknown", "")
}

/// The program that loads the shared libraries, at the path every glibc system has it.
#[must_use]
pub fn loader(target: Target) -> &'static str {
    if target == rt_names::LINUX_X64 { "/lib64/ld-linux-x86-64.so.2" } else { "/lib/ld-linux-aarch64.so.1" }
}

struct List {
    target: Target,
    inputs: Vec<Input>,
    errors: Vec<Diagnostic>,
}

impl List {
    /// Whether the folders of the target are there; one error says what is missing, instead of one per file.
    fn has_target(&mut self, libraries: &Path, c: &Path, libc: Libc) -> bool {
        let missing = [libraries, c].into_iter().find(|folder| !folder.is_dir());
        let Some(folder) = missing else {
            let found = libc == Libc::Musl || c.join("Scrt1.o").is_file();
            if !found {
                let message =
                    "the development files of glibc are not installed: `Scrt1.o` is in no folder of the system";
                let help = "Install the package `libc6-dev` (Debian, Ubuntu) or `glibc-devel` (Fedora, RHEL).";
                self.errors.push(Code::BuildTargetMissing.diagnostic(message).help(help));
            }
            return found;
        };
        let message =
            format!("the toolchain has no files for `{}`: `{}` does not exist", self.target.name, folder.display());
        self.errors.push(Code::BuildTargetMissing.diagnostic(message));
        false
    }

    fn installed(&mut self, path: PathBuf, kind: Kind, reason: Reason) {
        if path.is_file() {
            self.inputs.push(Input { path, kind, reason });
            return;
        }
        let message = format!("a file to build for `{}` is missing: `{}`", self.target.name, path.display());
        self.errors.push(Code::BuildTargetMissing.diagnostic(message));
    }

    fn extend<'p>(&mut self, paths: impl IntoIterator<Item = &'p PathBuf>, kind: Kind, reason: Reason) {
        self.inputs.extend(paths.into_iter().map(|path| Input { path: path.clone(), kind, reason }));
    }

    /// The C library `name` that a crate asks for: its static archive, or with glibc its shared library.
    fn c_library(&mut self, name: &str, program: &Program, c: &Path, libc: Libc) {
        let kinds: &[(&str, Kind)] = match libc {
            Libc::Musl => &[("a", Kind::Archive)],
            Libc::Gnu => &[("a", Kind::Archive), ("so", Kind::Shared)],
        };
        let folders = || program.ffi_search.iter().map(PathBuf::as_path).chain([c]);
        let found = kinds.iter().find_map(|&(extension, kind)| {
            let path =
                folders().map(|folder| folder.join(format!("lib{name}.{extension}"))).find(|path| path.is_file());
            Some(Input { path: path?, kind, reason: Reason::FfiLibrary })
        });
        if let Some(input) = found {
            self.inputs.push(input);
            return;
        }
        let (what, help) = match libc {
            Libc::Musl => (format!("there is no `lib{name}.a`"), Code::BuildDynamicLib.help().to_owned()),
            Libc::Gnu => ("it is not installed".to_owned(), format!("Install the development package of `{name}`.")),
        };
        let message = format!("a crate needs the C library `{name}`, and {what}");
        self.errors.push(Code::BuildDynamicLib.diagnostic(message).help(help));
    }

    /// The shared libraries of glibc by the names programs load them with, without the linker scripts of `libc.so`.
    fn glibc(&mut self, system: &Path, c: &Path) {
        let folders = [c.to_path_buf(), system.join("lib").join(multiarch(self.target)), system.join("lib64")];
        for name in ["libgcc_s.so.1", "libm.so.6", "libc.so.6"] {
            let reason = if name == "libgcc_s.so.1" { Reason::Unwinder } else { Reason::CLibrary };
            let found = folders.iter().map(|folder| folder.join(name)).find(|path| path.is_file());
            self.installed(found.unwrap_or_else(|| c.join(name)), Kind::Shared, reason);
        }
        self.installed(c.join("libc_nonshared.a"), Kind::Archive, Reason::CLibrary);
        self.installed(system.join(&loader(self.target)[1..]), Kind::Shared, Reason::CLibrary);
    }
}
