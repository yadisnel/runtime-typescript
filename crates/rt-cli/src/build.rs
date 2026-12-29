//! From a checked project to its executable (040 FR-008): its objects, which the cache keeps (018), the link and the
//! files of `dist/` (013).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{fs, io};

use rt_names::{LINUX_X64, LOCK_FILE, MANIFEST_FILE, Target};
use rt_pkg::archive::CHECKSUM;
use rt_pkg::lock::Lock;
use rt_pkg::store::user_cache;
use rt_project::analysis::Analysis;
use rt_project::project::{Project, toolchain};
use rt_project::schema;
use rtc_cache::Store;
use rtc_cache::trim::DEFAULT_MAX_SIZE;
use rtc_codegen_common::backend::{self, BuildMode, CodegenOptions};
use rtc_codegen_cranelift::Cranelift;
use rtc_diag::{Code, Diagnostic, Span};
use rtc_driver::locales::Locales;
use rtc_driver::{BuildError, Built, Driver, Lowered, Stage, Timings};
use rtc_link::dist::{DebugInfo, Dist};
use rtc_link::inputs::{Libc, Program, Toolchain, inputs};
use rtc_link::licenses;
use rtc_link::link::Link;
use rtc_link::manifest::{Backend, Manifest, Mode};
use rtc_link::sbom::{self, Contents};
use rtc_link::sections::Sections;

use crate::record::{self, LinkRecord};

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
    /// The options of the code generator.
    pub code: CodegenOptions,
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
    fn io(what: &Path, error: &io::Error) -> Self {
        Self::Other(format!("cannot write `{}`: {error}", what.display()))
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
    /// The files of the toolchain that the link read, and those it wrote.
    pub files: Vec<PathBuf>,
}

/// The code generator that takes a target of the command line.
#[must_use]
pub fn machine(target: Target) -> backend::Target {
    if target == LINUX_X64 { backend::Target::X64 } else { backend::Target::Arm64 }
}

fn driver<'a>(settings: &'a Settings, toolchain: &'a str) -> Driver<'a> {
    Driver { backend: &Cranelift, store: None, shared: None, options: &settings.code, toolchain }
}

/// The IR of the project.
///
/// # Errors
///
/// What the compiler does not compile.
pub fn lower(analysis: &Analysis, settings: &Settings) -> Result<Lowered, Failure> {
    let names = analysis.names();
    let files = analysis.files(&names);
    let lowered = driver(settings, "").lower(&analysis.checked.program, &files, Vec::new());
    let lowered = lowered.map_err(|error| refused(error, Some(analysis)))?;
    Ok(Lowered { zones: rt_project::zones::named(&analysis.checked), ..lowered })
}

/// What the build refuses, at its place. The modules of the toolchain that the program does not import are after its files,
/// and the person has no text of them to see: the message names the module.
fn refused(error: BuildError, analysis: Option<&Analysis>) -> Failure {
    match error {
        BuildError::Unsupported(all) => Failure::Found(
            all.into_iter()
                .map(|one| {
                    let (start, end) = one.place();
                    let message = format!("rt does not compile {} yet", one.what);
                    if let Some(file) = analysis.and_then(|analysis| analysis.typed.get(one.file)) {
                        let span = Span { file: *file, start, end };
                        return Code::BuildUnsupported.diagnostic(message).at(span, "");
                    }
                    let module = analysis.and_then(|analysis| analysis.checked.program.modules.get(one.file));
                    let name = module.map_or("the toolchain", |module| module.name.as_str());
                    Code::BuildUnsupported.diagnostic(format!("{message}, at byte {start} of {name}"))
                })
                .collect(),
        ),
        BuildError::Codegen(error) => Failure::Other(error.to_string()),
    }
}

/// The folder of the standard library in the cache of the user.
const STANDARD: &str = "std";

/// Keeps the cache of the user under the size that the manifest gives.
fn trim(project: &Project, settings: &Settings) {
    let given = schema::size(project.manifest.text("build.cache_size")).unwrap_or(DEFAULT_MAX_SIZE);
    if let Some(folder) = &settings.user_cache {
        Store::new(folder.clone()).trim(given);
    }
}

/// What the executable knows of its project when it runs (012 `contracts/program-object.md`).
fn settings_of(project: &Project, mode: BuildMode) -> String {
    let mode = if mode == BuildMode::Development { "build.mode=development\n" } else { "" };
    rt_project::settings::of(&project.manifest) + mode
}

/// Builds the executable of the project.
///
/// # Errors
///
/// A problem of the link, or a file that cannot be written.
pub fn build(project: &Project, mut lowered: Lowered, settings: &Settings) -> Result<Done, Failure> {
    lowered.program.settings = settings_of(project, settings.code.mode);
    let store = Store::new(settings.cache.clone());
    let locales =
        Locales { all: &project.manifest.names("i18n.locales"), usual: project.manifest.text("i18n.default") };
    let locales = rtc_driver::locales::section(&lowered.program, locales).map_err(Failure::Other)?;
    let zones = rtc_driver::zones::section(&lowered.program, lowered.zones.as_ref()).map_err(Failure::Other)?;
    let shared = settings.user_cache.as_ref().map(|folder| Store::new(folder.join(STANDARD)));
    let version = record::version();
    let driver = Driver { store: Some(&store), shared: shared.as_ref(), ..driver(settings, &version) };
    let built = driver.compile(lowered).map_err(|error| refused(error, None))?;
    if shared.is_some_and(|shared| shared.counts().1 > 0) {
        trim(project, settings);
    }
    // Two builds of a project write the same files, so the second waits for the first.
    let _lock = store.lock_link().map_err(|error| Failure::io(store.root(), &error))?;
    let start = Instant::now();
    let manifest = manifest(project, settings);
    let dist = Dist::new(&settings.out, file_name(project));
    let done = |files: Vec<PathBuf>| -> Result<Done, Failure> {
        let executable = dist.executable();
        let size = fs::metadata(&executable).map_err(|error| Failure::io(&executable, &error))?.len();
        let mut timings = built.timings.clone();
        timings.stages.push((Stage::Link, start.elapsed()));
        Ok(Done { executable, size, timings, warnings: warnings(&built), files })
    };
    let described = format!("{manifest:?} {:?} {} {locales:?} {zones:?}", settings.debug, settings.out.display());
    let record = LinkRecord::new(&store, built.objects.iter().map(|object| &*object.bytes), &described);
    if let Some(files) = record.unchanged() {
        return done(files);
    }
    let folder = store.link_folder(settings.target.name, settings.code.mode.name());
    let program = Program { application: objects(&folder, &built)?, ..Program::default() };
    let inputs = inputs(&Toolchain::new(toolchain()), settings.target, settings.libc, &program, Path::new("/"))
        .map_err(Failure::Found)?;
    let mut files: Vec<PathBuf> = inputs.iter().map(|input| input.path.clone()).collect();
    files.retain(|path| !path.starts_with(&folder) && path.is_file());
    files.push(record::program());
    let bill = bill(&manifest, &program, &packages(project)?);
    let licenses = licenses::text(&program.std_crates, settings.libc);
    let sections =
        Sections { sbom: &bill, licenses: &licenses, locales: &locales, zones: &zones, ..Sections::default() };
    let link = Link::read(inputs, &manifest, sections).map_err(|error| Failure::Other(error.to_string()))?;
    let linked = link.run(settings.debug.option(&dist.debug_name())).map_err(Failure::Found)?;
    dist.write(&linked, &bill).map_err(|error| Failure::Other(error.to_string()))?;
    files.extend(dist.written());
    record.keep(&files);
    done(files)
}

/// The name of the files of a build: that of the package, without its scope.
pub(crate) fn file_name(project: &Project) -> &str {
    let name = project.manifest.text("package.name");
    name.rsplit_once('/').map_or(name, |(_, name)| name)
}

/// The packages of other people that the project reaches, as the bill of materials has them.
fn packages(project: &Project) -> Result<Vec<sbom::Package>, Failure> {
    let failed = |trouble: rt_pkg::trouble::Trouble| Failure::Other(trouble.text());
    let place = project.place().map_err(failed)?;
    let reached = place.reached(&project.local(), user_cache().as_deref()).map_err(failed)?;
    let lock = Lock::read(&place.root).map_err(failed)?.unwrap_or_default();
    let locked = lock.packages.into_iter().filter_map(|package| {
        let folder = &reached.found.get(&package.name)?.folder;
        let text = fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap_or_default();
        let license = rt_project::manifest::read(&text, 0).ok().map(|read| read.text("package.license").to_owned());
        Some(sbom::Package {
            name: package.name,
            version: package.version,
            source: package.source,
            checksum: package.checksum?.trim_start_matches(CHECKSUM).to_owned(),
            license: license.filter(|license| !license.is_empty()),
        })
    });
    Ok(locked.collect())
}

/// The bill of materials of the executable.
fn bill(manifest: &Manifest, program: &Program, packages: &[sbom::Package]) -> String {
    sbom::json_of(&Contents {
        name: &manifest.name,
        version: &manifest.version,
        rt: &manifest.rt,
        source_date: manifest.source_date,
        packages,
        crates: &[],
        std_crates: &program.std_crates,
        libc: manifest.libc,
    })
}

/// Writes the objects where the linker reads them, by their place in the program.
fn objects(folder: &Path, built: &Built) -> Result<Vec<PathBuf>, Failure> {
    let failed = |error: io::Error| Failure::io(folder, &error);
    // Those of another program are not of this link.
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(failed(error)),
        _ => fs::create_dir_all(folder).map_err(failed)?,
    }
    let mut paths = Vec::with_capacity(built.objects.len());
    for (place, object) in built.objects.iter().enumerate() {
        let path = folder.join(format!("{place}.o"));
        fs::write(&path, &object.bytes).map_err(failed)?;
        paths.push(path);
    }
    Ok(paths)
}

fn warnings(built: &Built) -> Vec<String> {
    let damaged = built
        .damaged
        .iter()
        .map(|path| format!("`{}` was damaged in the cache; its module is compiled again", path.display()));
    let unwritten = built.unwritten.iter().map(|error| format!("the cache cannot be written: {error}"));
    damaged.chain(unwritten).collect()
}

fn manifest(project: &Project, settings: &Settings) -> Manifest {
    Manifest {
        name: project.manifest.text("package.name").to_owned(),
        version: project.manifest.text("package.version").to_owned(),
        rt: env!("CARGO_PKG_VERSION").to_owned(),
        abi: rt_abi::ABI_VERSION,
        target: settings.target,
        libc: settings.libc,
        mode: if settings.code.mode == BuildMode::Release { Mode::Release } else { Mode::Development },
        backend: Backend::Cranelift,
        source_date: std::env::var("SOURCE_DATE_EPOCH").ok().and_then(|seconds| seconds.parse().ok()),
        lock: fs::read(project.root().join(LOCK_FILE)).ok(),
        features: Vec::new(),
        functions: Vec::new(),
    }
}

/// The form of the program that `--emit` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emit {
    /// The IR of rt.
    Ir,
    /// The IR of Cranelift.
    Clif,
}

impl Emit {
    /// The form with a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ir" => Some(Self::Ir),
            "clif" => Some(Self::Clif),
            _ => None,
        }
    }
}

/// Writes the modules of a program to `.rt/ir/` or `.rt/clif/`, one file for each, and gives the paths.
///
/// # Errors
///
/// What the code generator refuses, or a file that cannot be written.
pub fn emit(form: Emit, folder: &Path, lowered: &Lowered, settings: &Settings) -> Result<Vec<PathBuf>, Failure> {
    let folder = folder.join(match form {
        Emit::Ir => ".rt/ir",
        Emit::Clif => ".rt/clif",
    });
    let written = lowered.program.modules.iter().map(|module| match form {
        Emit::Ir => {
            let path = folder.join(format!("{}.ir", module.name.replace('%', "%25").replace('/', "%2F")));
            let text = rtc_ir::printer::print(module);
            let written = fs::create_dir_all(&folder).and_then(|()| fs::write(&path, text));
            written.map(|()| path).map_err(|error| Failure::io(&folder, &error))
        }
        Emit::Clif => {
            let functions = rtc_codegen_cranelift::clif(module, &settings.code);
            let functions = functions.map_err(|error| Failure::Other(error.to_string()))?;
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
