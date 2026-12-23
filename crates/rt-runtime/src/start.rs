//! The start of an executable of rt (013 FR-005). The C library calls `main` of the crate `rt-start`, which finds the
//! sections of the executable and calls `run`: it answers the options `--rt-*` that only print, or registers the types
//! of the program, starts the cores and initializes the modules on each one.

use std::ffi::OsString;
use std::fmt;
use std::sync::OnceLock;

use rt_abi::settled::Settled;

/// What the linker puts in every executable (`contracts/sections.md` of 013).
#[derive(Clone, Copy, Debug)]
pub struct Image {
    /// `.rt_manifest`.
    pub manifest: &'static [u8],
    /// `.rt_types`, the table of `TypeInfo::register_table` of `rt-gc`.
    pub types: &'static [u32],
    /// `.rt_locales`, empty in a program that does not use `Intl`.
    pub locales: &'static [u8],
}

/// What the program object defines (`contracts/program-object.md` of 012).
#[derive(Clone, Copy, Debug)]
pub struct Program {
    /// Runs the initializers of the modules, in order, and gives what waits for those that wait, if any does.
    pub initialize: fn() -> Option<Settled>,
    /// Reports the module bindings of the core to the collector.
    pub roots: rt_gc::roots::RootSource,
}

/// The arguments of the process, the program first.
static ARGUMENTS: OnceLock<Vec<OsString>> = OnceLock::new();

/// Keeps the arguments that C gave to `main`: with musl the standard library of Rust does not know them.
pub fn set_arguments(arguments: Vec<OsString>) {
    let _ = ARGUMENTS.set(arguments);
}

/// The arguments of the process, the program first.
#[must_use]
pub fn arguments() -> &'static [OsString] {
    ARGUMENTS.get_or_init(|| std::env::args_os().collect())
}

/// A text of `.rt_manifest`, which an option prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// The build manifest, in JSON: `--rt-info`.
    Info,
    /// The bill of materials, in `CycloneDX` JSON: `--rt-sbom`.
    Sbom,
    /// The licenses: `--rt-licenses` (D-015).
    Licenses,
}

impl Text {
    const ALL: [Self; 3] = [Self::Info, Self::Sbom, Self::Licenses];

    fn option(self) -> String {
        let name = match self {
            Self::Info => "info",
            Self::Sbom => "sbom",
            Self::Licenses => "licenses",
        };
        format!("--{}-{name}", rt_names::PRODUCT)
    }

    /// The text that the first argument after the program asks for. The other arguments are of the program.
    #[must_use]
    pub fn asked(arguments: &[OsString]) -> Option<Self> {
        let first = arguments.get(1)?;
        Self::ALL.into_iter().find(|text| *first == *text.option())
    }

    /// The text in `.rt_manifest`.
    ///
    /// # Errors
    ///
    /// [`DamagedManifest`] when the section does not have the layout of this version.
    pub fn of(self, manifest: &[u8]) -> Result<&str, DamagedManifest> {
        const HEADER: [u8; 8] = *b"RTMF\x01\0\0\0";
        const ENTRY: usize = 16;
        let entry = HEADER.len() + self as usize * ENTRY;
        let number = |at: usize| {
            let bytes = manifest.get(at..at + 8)?.try_into().ok()?;
            usize::try_from(u64::from_le_bytes(bytes)).ok()
        };
        let text = || {
            let (start, len) = (number(entry)?, number(entry + 8)?);
            std::str::from_utf8(manifest.get(start..start.checked_add(len)?)?).ok()
        };
        manifest.starts_with(&HEADER).then(text).flatten().ok_or(DamagedManifest)
    }
}

/// `.rt_manifest` is not the one the linker wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamagedManifest;

impl fmt::Display for DamagedManifest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the section .rt_manifest of the executable is damaged")
    }
}

impl std::error::Error for DamagedManifest {}

/// The exit code of an executable that is damaged (`EX_SOFTWARE` of `sysexits.h`).
#[cfg(target_os = "linux")]
const DAMAGED_EXIT_CODE: i32 = 70;
/// The exit code when the standard output does not take the text (`EX_IOERR`).
#[cfg(target_os = "linux")]
const OUTPUT_EXIT_CODE: i32 = 74;
/// The exit code when the machine or the environment do not let the cores start (`EX_CONFIG`).
#[cfg(target_os = "linux")]
const CONFIGURATION_EXIT_CODE: i32 = 78;

/// The module bindings of the program, for the start hook of each core.
#[cfg(target_os = "linux")]
static ROOTS: OnceLock<rt_gc::roots::RootSource> = OnceLock::new();

/// Runs the program and gives the exit code of the process. The modules are initialized once on each core, with its heap
/// ready, and a core with timers goes on until the last one ends.
#[cfg(target_os = "linux")]
#[must_use]
pub fn run(image: Image, program: Program) -> i32 {
    if let Some(text) = Text::asked(arguments()) {
        return print(text, image.manifest);
    }
    rt_gc::TypeInfo::register_table(image.types);
    if !image.locales.is_empty() {
        rt_abi::intl_entry::set_section(image.locales);
    }
    let _ = ROOTS.set(program.roots);
    crate::use_collector();
    crate::on_core_start(|_| {
        if let Some(&roots) = ROOTS.get() {
            rt_gc::Heap::add_root_source(roots);
        }
    });
    match crate::Runtime::builder().build() {
        Ok(runtime) => runtime.run(move |_| async move {
            match crate::turn(crate::Owner::CORE, program.initialize).await {
                Ok(Some(started)) => {
                    if let Err(rejection) = started.await {
                        rt_abi::fail::end_uncaught(&rejection.text());
                    }
                }
                Ok(None) => {}
                Err(failure) => rt_abi::fail::end_uncaught(&failure.to_string()),
            }
            rt_abi::timers::Idle.await;
            // A callback that yielded goes on, and it may set another timer.
            while crate::Owner::CORE.is_parked() {
                crate::Owner::CORE.free().await;
                rt_abi::timers::Idle.await;
            }
            0
        }),
        Err(error) => {
            eprintln!("error: {error}");
            CONFIGURATION_EXIT_CODE
        }
    }
}

#[cfg(target_os = "linux")]
fn print(text: Text, manifest: &[u8]) -> i32 {
    use std::io::Write as _;
    let text = match text.of(manifest) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: {error}");
            return DAMAGED_EXIT_CODE;
        }
    };
    let mut out = std::io::stdout().lock();
    match writeln!(out, "{}", text.trim_end()).and_then(|()| out.flush()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("error: the text cannot be written: {error}");
            OUTPUT_EXIT_CODE
        }
    }
}
