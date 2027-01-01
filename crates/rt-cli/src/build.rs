//! From a checked project to its executable: its objects, which the cache keeps, the link and the
//! files of `dist/`.

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{fs, io, thread};

use rt_names::{LINUX_X64, LOCK_FILE, Target};
use rt_project::analysis::Analysis;
use rt_project::assets::Assets;
use rt_project::pool::Threads;
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::schema;
use rtc_cache::Store;
use rtc_cache::trim::DEFAULT_MAX_SIZE;
use rtc_codegen_common::backend::{self, BuildMode, CodegenOptions};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_llvm::{LlvmBackend, Profile};
use rtc_diag::{Code, Diagnostic, Span};
use rtc_driver::locales::Locales;
use rtc_driver::{BuildError, Built, Driver, Lowered, PageRoute, Shared, Stage, Timings};
use rtc_link::dist::{DebugInfo, Dist};
use rtc_link::inputs::{Libc, Program, Toolchain, inputs};
use rtc_link::licenses;
use rtc_link::link::{Link, Linked};
use rtc_link::manifest::{Backend, Manifest, Mode};
use rtc_link::sbom::{self, Contents, Package};
use rtc_link::sections::Sections;

use crate::analyze::{History, Kind, Sizes};
use crate::assets::{Files, Placing};
use crate::bill::{self, Parts};
use crate::cmd::test::coverage;
use crate::compiled;
use crate::crates::Native;
use crate::record::{self, LinkRecord};
use crate::release;

/// What the command line and the manifest say of a build.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Where the program runs.
    pub target: Target,
    /// The C library.
    pub libc: Libc,
    /// What happens with the debugging information.
    pub debug: DebugInfo,
    /// The folder of the results.
    pub out: PathBuf,
    /// The folder of the cache.
    pub cache: PathBuf,
    /// The folder of the cache that every project of the user shares.
    pub user_cache: Option<PathBuf>,
    /// The package that `--keep` names, whose exports are all compiled.
    pub kept: Option<String>,
    /// Whether nothing is asked of the network.
    pub is_offline: bool,
    /// Where the assets are served from, when it is not the program.
    pub cdn: Option<String>,
    /// Where the program that serves the assets has them.
    pub placing: Placing,
    /// The options of the code generator.
    pub code: CodegenOptions,
    /// The code generator of a release build.
    pub llvm: LlvmBackend,
    /// The Rust crates of the project.
    pub native: Native,
    /// The settings of the runtime that go before those of the manifest, `key=value` in each line.
    pub runtime: &'static str,
    /// Whether [`Done::command`] is wanted.
    pub is_verbose: bool,
    /// Where the list of the places that the program counts goes, for a program that counts them.
    pub places: Option<PathBuf>,
}

/// Why a build has no executable.
#[derive(Debug)]
pub enum Failure {
    /// Problems of the program or of the link.
    Found(Vec<Diagnostic>),
    /// Something else, in one line.
    Other(String),
}

impl Failure {
    pub(crate) fn io(what: &Path, error: &io::Error) -> Self {
        Self::Other(format!("cannot write `{}`: {error}", what.display()))
    }
}

impl From<ProjectError> for Failure {
    fn from(error: ProjectError) -> Self {
        Self::Other(error.text())
    }
}

/// What a build made.
#[derive(Debug)]
pub struct Done {
    /// The executable.
    pub executable: PathBuf,
    /// Its bytes.
    pub size: u64,
    /// How long each stage took.
    pub timings: Timings,
    /// What the person should know, one line for each.
    pub warnings: Vec<String>,
    /// The link as a command line, when it was asked for and there was one.
    pub command: Option<String>,
    /// The files of the toolchain that the link read, and those it wrote.
    pub files: Vec<PathBuf>,
}

/// The code generator that takes a target of the command line.
#[must_use]
pub fn machine(target: Target) -> backend::Target {
    if target == LINUX_X64 { backend::Target::X64 } else { backend::Target::Arm64 }
}

/// The driver of the first stages, whose back end is not used.
fn driver<'a>(settings: &'a Settings, toolchain: &'a str) -> Driver<'a> {
    let coverage = settings.places.is_some();
    Driver {
        backend: &Cranelift,
        store: None,
        shared: &[],
        options: &settings.code,
        toolchain,
        coverage,
        kept: settings.kept.as_deref(),
    }
}

/// The IR of the project, whose pages the program makes for each request.
///
/// # Errors
///
/// What the compiler does not compile.
pub fn lower(analysis: &Analysis, settings: &Settings) -> Result<Lowered, Failure> {
    lower_with(analysis, settings, &[])
}

/// The IR of the project, with the functions that make `pages` in the build.
///
/// # Errors
///
/// What the compiler does not compile.
pub fn lower_with(analysis: &Analysis, settings: &Settings, pages: &[PageRoute]) -> Result<Lowered, Failure> {
    let names = analysis.names();
    let files = analysis.files(&names);
    let driver = driver(settings, "");
    let lowered = driver.lower_with_pages(&analysis.checked.program, &files, (Vec::new(), pages));
    let mut lowered = lowered.map_err(|error| {
        refused(error, &analysis.typed, |file| {
            analysis.checked.program.module(file).map_or_else(String::new, |module| module.name.clone())
        })
    })?;
    if let Some(path) = &settings.places {
        fs::write(path, coverage::starts(&analysis.checked.program)).map_err(|error| Failure::io(path, &error))?;
    }
    let front = [(Stage::Parsing, analysis.times.parsing), (Stage::Types, analysis.times.types)];
    lowered.timings.stages.splice(..0, front);
    Ok(Lowered { zones: rt_project::zones::named(&analysis.checked), ..lowered })
}

/// What the build refuses, at its place. A module that the checker adds has no source among those of the project, which
/// are `typed`, so the message has its name.
fn refused(error: BuildError, typed: &[usize], name: impl Fn(usize) -> String) -> Failure {
    match error {
        BuildError::Unsupported(all) => Failure::Found(
            all.into_iter()
                .map(|one| {
                    let (start, end) = one.place();
                    let message = format!("rt does not compile {} yet", one.what);
                    match typed.get(one.file) {
                        Some(&file) => Code::BuildUnsupported.diagnostic(message).at(Span { file, start, end }, ""),
                        None => Code::BuildUnsupported
                            .diagnostic(format!("{message}, at byte {start} of {}", name(one.file))),
                    }
                })
                .collect(),
        ),
        BuildError::Codegen(error) => Failure::Other(error.to_string()),
    }
}

/// The folder of the standard library in the cache of the user, and the one of the packages.
const STANDARD: &str = "std";
const PACKAGES: &str = "deps";

/// The caches of the user that a build reads, with the code that the registries have of its packages, and what the person
/// should know of that code.
fn caches(parts: &Parts, settings: &Settings) -> (Vec<Shared>, Vec<String>) {
    let Some(folder) = &settings.user_cache else { return (Vec::new(), Vec::new()) };
    let unsigned = compiled::bring(parts, folder, settings);
    (shared(folder, parts), unsigned)
}

/// The folder of a version of a package in the cache of the user.
pub(crate) fn package_cache(cache: &Path, package: &Package) -> PathBuf {
    cache.join(PACKAGES).join(format!("{}@{}", package.name, package.version))
}

/// The caches in `folder`, the one of the user, for the standard library and for each version of a package. The key of an
/// object comes from its code, so a package that changes without another version is compiled again.
fn shared(folder: &Path, parts: &Parts) -> Vec<Shared> {
    let standard = Shared { prefix: "rt:".to_owned(), store: Store::new(folder.join(STANDARD)) };
    let of_package = |package: &Package| Shared {
        prefix: format!("{}/", package.name),
        store: Store::new(package_cache(folder, package)),
    };
    std::iter::once(standard).chain(parts.packages.iter().map(of_package)).collect()
}

/// The most that the cache of the user takes, and that of the project: what the manifest gives.
fn cache_size(project: &Project) -> u64 {
    schema::size(project.manifest.text("build.cache_size")).unwrap_or(DEFAULT_MAX_SIZE)
}

/// What the executable knows of its project when it runs (`contracts/program-object.md`).
fn settings_of(project: &Project, lowered: &Lowered, settings: &Settings) -> String {
    let mode = if settings.code.mode == BuildMode::Development { "build.mode=development\n" } else { "" };
    let version = project.manifest.text("package.version");
    let (rt, target) = (env!("CARGO_PKG_VERSION"), settings.target.name);
    // For the metric `rt_build_info`.
    let build = format!("package.version={version}\nbuild.rt={rt}\nbuild.target={target}\n");
    // The runtime takes the first line of each key.
    let config = if defines_settings(lowered) { "config.defined=true\n" } else { "" };
    let server = if lowered.serves_in_code { "server.in_code=true\n" } else { "" };
    // The policy of the answers lets the pages have their assets from there.
    let cdn = settings.cdn.as_deref().map(|cdn| format!("build.assets.cdn={}\n", origin(cdn))).unwrap_or_default();
    settings.runtime.to_owned() + &rt_project::settings::of(&project.manifest) + mode + &build + &cdn + config + server
}

/// The scheme and the host of an address.
fn origin(address: &str) -> &str {
    let host = address.find("://").map_or(0, |place| place + 3);
    address[host..].find('/').map_or(address, |place| &address[..host + place])
}

/// Whether a program has settings of its own, those of `defineConfig`, which its executable reads to check its
/// configuration.
fn defines_settings(lowered: &Lowered) -> bool {
    /// The function of the runtime that reads their file.
    const READS: &str = "rt_settings_read";
    lowered.program.modules.iter().flat_map(|module| &module.runtime).any(|function| function.name == READS)
}

/// The locale of a project that names none (`contracts/manifest-schema.md`).
const USUAL_LOCALE: &str = "en";

/// The section `.rt_locales` of the program.
///
/// # Errors
///
/// A locale of the manifest that rt has no data for.
pub(crate) fn locales(project: &Project, lowered: &Lowered) -> Result<Vec<u8>, Failure> {
    let mut all = project.manifest.texts("i18n.locales");
    if all.is_empty() {
        all.push(USUAL_LOCALE);
    }
    let usual = Some(project.manifest.text("i18n.default")).filter(|tag| !tag.is_empty()).unwrap_or(USUAL_LOCALE);
    let locales = Locales { all: &all, usual };
    rtc_driver::locales::section(&lowered.program, locales).map_err(Failure::Other)
}

/// Builds the executable of the project.
///
/// # Errors
///
/// A problem of the link, or a file that cannot be written.
pub fn build(project: &Project, lowered: Lowered, assets: &Assets, settings: &Settings) -> Result<Done, Failure> {
    build_with(project, lowered, (assets, &[]), settings)
}

/// Builds the executable of the project with `pages`, its section `.rt_pages`.
///
/// # Errors
///
/// A problem of the link, or a file that cannot be written.
pub fn build_with(
    project: &Project,
    mut lowered: Lowered,
    (assets, pages): (&Assets, &[u8]),
    settings: &Settings,
) -> Result<Done, Failure> {
    lowered.program.settings = settings_of(project, &lowered, settings);
    let store = Store::new(settings.cache.clone());
    let locales = locales(project, &lowered)?;
    let zones = rtc_driver::zones::section(&lowered.program, lowered.zones.as_ref()).map_err(Failure::Other)?;
    let parts = bill::parts(project)?;
    let (shared, unsigned) = caches(&parts, settings);
    let functions = std::mem::take(&mut lowered.functions);
    let version = record::version();
    let backend = release::backend(settings)?;
    let driver = Driver { backend: &*backend, store: Some(&store), shared: &shared, ..driver(settings, &version) };
    let (built, served) = thread::scope(|scope| {
        let served = scope.spawn(|| Files::made(project, assets, settings, &store));
        // Each change adds an object. An entry that goes while this build looks for it is made again.
        scope.spawn(|| store.trim_entries(cache_size(project)));
        let built = driver.compile(lowered).map_err(|error| refused(error, &[], |_| String::new()));
        (built, served.join().unwrap_or_else(|panic| resume_unwind(panic)))
    });
    let (built, served) = (built?, served?);
    let is_larger = shared.iter().any(|shared| shared.store.counts().1 > 0);
    if let Some(folder) = settings.user_cache.as_ref().filter(|_| is_larger) {
        Store::new(folder.clone()).trim(cache_size(project));
    }
    // Two builds of a project write the same files, so the second waits for the first.
    let _lock = store.lock_link().map_err(|error| Failure::io(store.root(), &error))?;
    let start = Instant::now();
    let manifest = manifest(project, settings, &functions)?;
    let dist = Dist::new(&settings.out, file_name(project));
    let done = |command: Option<String>, files: Vec<PathBuf>| -> Result<Done, Failure> {
        let executable = dist.executable();
        let size = fs::metadata(&executable).map_err(|error| Failure::io(&executable, &error))?.len();
        let mut timings = built.timings.clone();
        timings.stages.push((Stage::Link, start.elapsed()));
        let warnings = warnings(&unsigned, &built, settings);
        Ok(Done { executable, size, timings, warnings, command, files })
    };
    let made = Made {
        built: &built,
        parts: &parts,
        served: &served,
        manifest: &manifest,
        functions: &functions,
        locales: &locales,
        zones: &zones,
        pages,
    };
    let record = made.record(&store, settings);
    if let Some(files) = record.unchanged() {
        return done(None, files);
    }
    let (command, files) = link(settings, &made, (&store, &dist))?;
    record.keep(&files);
    done(command, files)
}

/// What goes into the files of a build.
struct Made<'a> {
    built: &'a Built,
    parts: &'a Parts,
    served: &'a Files,
    manifest: &'a Manifest,
    functions: &'a str,
    locales: &'a [u8],
    zones: &'a [u8],
    pages: &'a [u8],
}

impl Made<'_> {
    fn record<'a>(&self, store: &'a Store, settings: &Settings) -> LinkRecord<'a> {
        let objects = self.built.objects.iter().map(|object| &*object.bytes).collect();
        let hashes = Threads(settings.code.workers.get()).each(objects, rt_blake3::hash);
        LinkRecord::new(store, &hashes, &self.described(settings))
    }

    /// All that changes the files besides the objects: with the same text, those of the last build are right.
    fn described(&self, Settings { debug, out, native, .. }: &Settings) -> String {
        let Self { parts, manifest, functions, locales, zones, .. } = self;
        let (out, served, pages) = (out.display(), self.served.described(), rt_blake3::hash(self.pages));
        format!(
            "{manifest:?} {parts:?} {debug:?} {out} {locales:?} {zones:?} {functions:?} {native:?} {served} {pages:?}"
        )
    }
}

/// Links the executable and writes it with the files next to it. Gives the command line when it is wanted, and the files
/// that it read and wrote.
fn link(
    settings: &Settings,
    made: &Made<'_>,
    (store, dist): (&Store, &Dist),
) -> Result<(Option<String>, Vec<PathBuf>), Failure> {
    let folder = store.link_folder(settings.target.name, settings.code.mode.name());
    let is_release = settings.code.mode == BuildMode::Release;
    let profile = is_release && settings.llvm.profile.is_generated();
    let program = Program {
        application: objects(&folder, made.built, Threads(settings.code.workers.get()))?,
        profile,
        ..settings.native.program()
    };
    let inputs = inputs(&Toolchain::new(toolchain()), settings.target, settings.libc, &program, Path::new("/"))
        .map_err(Failure::Found)?;
    let mut files: Vec<PathBuf> = inputs.iter().map(|input| input.path.clone()).collect();
    files.retain(|path| !path.starts_with(&folder) && path.is_file());
    files.push(record::program());
    if is_release {
        files.extend([release::bitcode(settings)].into_iter().filter(|path| path.is_file()));
        if let Profile::Use { path, .. } = &settings.llvm.profile {
            files.push(path.clone());
        }
    }
    let bill = bill(made.manifest, &program, &made.parts.packages, &settings.native.crates);
    let licenses = licenses::text(&program.std_crates, settings.libc);
    let assets = made.served.section()?;
    let sections = Sections {
        assets: &assets,
        sbom: &bill,
        licenses: &licenses,
        functions: made.functions.as_bytes(),
        locales: made.locales,
        zones: made.zones,
        pages: made.pages,
    };
    let link = Link::read(inputs, made.manifest, sections, settings.code.workers.get())
        .map_err(|error| Failure::Other(error.to_string()))?;
    let command = settings.is_verbose.then(|| command_line(&link.arguments(&dist.executable())));
    let linked = link.run(settings.debug.option(&dist.debug_name())).map_err(Failure::Found)?;
    let written = dist.write(&linked, &bill).and_then(|()| made.served.write(dist));
    files.extend(written.map_err(|error| Failure::Other(error.to_string()))?);
    files.extend(dist.written());
    let sizes = sizes(made, &linked, &folder);
    History::new(&folder).keep(&sizes).map_err(|error| Failure::io(&folder, &error))?;
    Ok((command, files))
}

/// The arguments as a shell reads them.
fn command_line(arguments: &[OsString]) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c);
    let quoted = arguments.iter().map(|argument| {
        let argument = argument.to_string_lossy();
        if argument.chars().all(is_plain) {
            argument.into_owned()
        } else {
            format!("'{}'", argument.replace('\'', r"'\''"))
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

/// What takes the room of the executable.
fn sizes(made: &Made<'_>, linked: &Linked, folder: &Path) -> Sizes {
    let is_release = made.manifest.mode == Mode::Release;
    let mut sizes = Sizes::default();
    sizes.add(Kind::Executable, &made.manifest.name, linked.executable.len() as u64);
    for (name, bytes) in &linked.sizes.sections {
        sizes.add(Kind::Section, name, *bytes);
    }
    for (name, bytes) in &linked.sizes.objects {
        // An object of the program has its place as its name, and one of a library that of the library before its own.
        let place = Path::new(name).strip_prefix(folder).ok().and_then(Path::file_stem).and_then(OsStr::to_str);
        if let Some(object) = place.and_then(|place| made.built.objects.get(place.parse::<usize>().ok()?)) {
            if !is_release {
                sizes.add(Kind::Module, &object.name, *bytes);
            }
        } else {
            let library = name.split('(').next().unwrap_or(name);
            sizes.add(Kind::Library, library.rsplit('/').next().unwrap_or(library), *bytes);
        }
    }
    // The code of a release build is not by modules, but the tables of its lines are.
    for object in made.built.objects.iter().filter(|_| is_release) {
        let code: u32 = object.lines.functions.iter().map(|function| function.size).sum();
        if code > 0 {
            sizes.add(Kind::Module, &object.name, u64::from(code));
        }
    }
    for (name, bytes) in made.served.sizes() {
        sizes.add(Kind::Asset, &name, bytes);
    }
    sizes
}

/// The name of the files of a build: that of the package, without its scope.
pub(crate) fn file_name(project: &Project) -> &str {
    let name = project.manifest.text("package.name");
    name.rsplit_once('/').map_or(name, |(_, name)| name)
}

/// The bill of materials of the executable.
fn bill(manifest: &Manifest, program: &Program, packages: &[Package], crates: &[sbom::Crate]) -> String {
    sbom::json_of(&Contents {
        name: &manifest.name,
        version: &manifest.version,
        rt: &manifest.rt,
        source_date: manifest.source_date,
        packages,
        crates,
        std_crates: &program.std_crates,
        libc: manifest.libc,
    })
}

/// Writes the objects where the linker reads them, by their place in the program.
fn objects(folder: &Path, built: &Built, threads: Threads) -> Result<Vec<PathBuf>, Failure> {
    let failed = |error: io::Error| Failure::io(folder, &error);
    // Those of another program are not of this link.
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(failed(error)),
        _ => fs::create_dir_all(folder).map_err(failed)?,
    }
    let write = |(place, bytes): (usize, &[u8])| {
        let path = folder.join(format!("{place}.o"));
        fs::write(&path, bytes).map(|()| path)
    };
    let objects = built.objects.iter().map(|object| &*object.bytes).enumerate().collect();
    threads.each(objects, write).into_iter().collect::<io::Result<_>>().map_err(failed)
}

/// What the person should know of a build, after what is known of the code of its packages.
fn warnings(unsigned: &[String], built: &Built, settings: &Settings) -> Vec<String> {
    let damaged = built
        .damaged
        .iter()
        .map(|path| format!("`{}` was damaged in the cache; its module is compiled again", path.display()));
    let unwritten = built.unwritten.iter().map(|error| format!("the cache cannot be written: {error}"));
    let (found, all) = settings.llvm.matches.counts();
    let unmatched = (found < all).then(|| {
        format!("the profile has the runs of {found} of the {all} functions; the others are optimized without it")
    });
    unsigned.iter().cloned().chain(damaged).chain(unwritten).chain(unmatched).collect()
}

/// The variable that gives a build its date, so that two builds have the same bytes.
const DATE: &str = "SOURCE_DATE_EPOCH";
/// The first second of the year 10000, whose date has no form in the bill of materials.
const END_OF_DATES: u64 = 253_402_300_800;

/// The seconds since 1970 of `SOURCE_DATE_EPOCH`, when it is set.
///
/// # Errors
///
/// Something else than such a number.
pub(crate) fn source_date() -> Result<Option<u64>, Failure> {
    let Some(given) = std::env::var_os(DATE) else { return Ok(None) };
    let given = given.to_string_lossy();
    let seconds = given.parse().ok().filter(|seconds| *seconds < END_OF_DATES);
    let wrong =
        || format!("`{DATE}` is `{given}`, and it has to be the seconds since 1970 of a date before the year 10000");
    seconds.map(Some).ok_or_else(|| Failure::Other(wrong()))
}

/// The manifest of the executable, whose section `.rt_fn` is `functions`.
fn manifest(project: &Project, settings: &Settings, functions: &str) -> Result<Manifest, Failure> {
    let names = functions.lines().filter_map(|line| line.split_once('\t')).map(|(name, _)| name.to_owned());
    let rtx = project.manifest.on("features.rtx").then(|| "rtx".to_owned());
    Ok(Manifest {
        name: project.manifest.text("package.name").to_owned(),
        version: project.manifest.text("package.version").to_owned(),
        rt: env!("CARGO_PKG_VERSION").to_owned(),
        abi: rt_abi::ABI_VERSION,
        target: settings.target,
        libc: settings.libc,
        mode: if settings.code.mode == BuildMode::Release { Mode::Release } else { Mode::Development },
        backend: if settings.code.mode == BuildMode::Release { Backend::Llvm } else { Backend::Cranelift },
        source_date: source_date()?,
        lock: fs::read(project.root().join(LOCK_FILE)).ok(),
        features: rtx.into_iter().collect(),
        functions: names.collect(),
    })
}

/// The form of the program that `--emit` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emit {
    /// The IR of rt.
    Ir,
    /// The IR of Cranelift.
    Clif,
    /// The IR of LLVM, as a release build writes it.
    Llvm,
    /// The assembly of a release build, of each module by itself.
    Asm,
}

impl Emit {
    /// The form with a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ir" => Some(Self::Ir),
            "clif" => Some(Self::Clif),
            "llvm" => Some(Self::Llvm),
            "asm" => Some(Self::Asm),
            _ => None,
        }
    }

    /// Whether it is a form that only a release build has.
    #[must_use]
    pub fn is_release(self) -> bool {
        matches!(self, Self::Llvm | Self::Asm)
    }
}

/// Writes the text of the module `name` in `folder` and gives its path.
fn write_text(folder: &Path, name: &str, extension: &str, text: &str) -> Result<PathBuf, Failure> {
    let path = folder.join(format!("{}.{extension}", name.replace('%', "%25").replace('/', "%2F")));
    let written = fs::create_dir_all(folder).and_then(|()| fs::write(&path, text));
    written.map(|()| path).map_err(|error| Failure::io(folder, &error))
}

/// Writes the modules of a program to `.rt/<form>/`, one file for each, and gives the paths.
///
/// # Errors
///
/// What the code generator refuses, or a file that cannot be written.
pub fn emit(form: Emit, folder: &Path, lowered: &Lowered, settings: &Settings) -> Result<Vec<PathBuf>, Failure> {
    let folder = folder.join(match form {
        Emit::Ir => ".rt/ir",
        Emit::Clif => ".rt/clif",
        Emit::Llvm => ".rt/llvm",
        Emit::Asm => ".rt/asm",
    });
    let refused = |error: backend::CodegenError| Failure::Other(error.to_string());
    let written = lowered.program.modules.iter().map(|module| match form {
        Emit::Ir => write_text(&folder, &module.name, "ir", &rtc_ir::printer::print(module)),
        Emit::Llvm => {
            write_text(&folder, &module.name, "ll", &settings.llvm.ir(module, &settings.code).map_err(refused)?)
        }
        Emit::Asm => {
            write_text(&folder, &module.name, "s", &settings.llvm.assembly(module, &settings.code).map_err(refused)?)
        }
        Emit::Clif => {
            let functions = rtc_codegen_cranelift::clif(module, &settings.code);
            let functions = functions.map_err(refused)?;
            rtc_codegen_cranelift::write_clif(&folder, &module.name, &functions)
                .map_err(|error| Failure::io(&folder, &error))
        }
    });
    written.collect()
}

/// The table of `--timings`: the stages, the modules and how many came from the cache.
#[must_use]
pub fn table(timings: &Timings) -> String {
    let mut out = String::new();
    let mut line = |time: std::time::Duration, what: &str| {
        // Writing to a string cannot fail.
        let _ = writeln!(out, "{:>9.1} ms  {what}", time.as_secs_f64() * 1000.0);
    };
    for (stage, time) in &timings.stages {
        line(*time, &stage.to_string());
    }
    for module in &timings.modules {
        line(module.time, &format!("  {}{}", module.name, if module.cached { " (cache)" } else { "" }));
    }
    let (all, compiled) = (timings.modules.len(), timings.compiled().count());
    let rate = ((all - compiled) * 100).checked_div(all).unwrap_or(0);
    let _ = writeln!(out, "{compiled} of {all} objects compiled, {rate} % from the cache");
    out
}

#[cfg(test)]
mod tests {
    use rtc_lower::Unsupported;
    use rtc_swc::common;

    use super::*;

    #[test]
    fn the_origin_of_an_address_has_no_path() {
        assert_eq!(origin("https://cdn.example.com/a/b"), "https://cdn.example.com");
        assert_eq!(origin("http://[::1]:80"), "http://[::1]:80");
    }

    #[test]
    fn what_a_module_of_the_library_has_is_shown_with_its_name() {
        let one = |file| Unsupported {
            file,
            span: common::Span { lo: common::BytePos(4), hi: common::BytePos(6) },
            what: "it".to_owned(),
        };
        let failure = refused(BuildError::Unsupported(vec![one(0), one(5)]), &[7], |file| format!("rt:module{file}"));
        let Failure::Found(found) = failure else { panic!("{failure:?}") };
        let places: Vec<_> =
            found.iter().map(|one| one.primary.as_ref().map(|at| (at.span.file, at.span.start))).collect();
        assert_eq!(places, [Some((7, 3)), None]);
        assert_eq!(found[1].message, "rt does not compile it yet, at byte 3 of rt:module5");
    }
}
