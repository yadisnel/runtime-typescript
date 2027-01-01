//! The start of an executable of rt. The C library calls `main` of the crate `rt-start`, which finds the
//! sections of the executable and calls `run`: it answers the options `--rt-*` that only print, or registers the types
//! of the program, starts the cores and initializes the modules on each one.

use std::ffi::OsString;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use rt_abi::settled::Settled;

#[cfg(target_os = "linux")]
use crate::app;
use crate::settings::Settings;

/// What the linker puts in every executable (`contracts/sections.md`).
#[derive(Clone, Copy, Debug)]
pub struct Image {
    /// `.rt_manifest`.
    pub manifest: &'static [u8],
    /// `.rt_types`, the table of `TypeInfo::register_table` of `rt-gc`.
    pub types: &'static [u32],
    /// `.rt_locales`, empty in a program that does not use `Intl`.
    pub locales: &'static [u8],
    /// `.rt_zones`, empty in a program without time zones.
    pub zones: &'static [u8],
}

/// What the program object defines (`contracts/program-object.md`).
#[derive(Clone, Copy, Debug)]
pub struct Program {
    /// Runs the initializers of the modules, in order, and gives what waits for those that wait, if any does.
    pub initialize: fn() -> Option<Settled>,
    /// Reports the module bindings of the core to the collector.
    pub roots: rt_gc::roots::RootSource,
    /// Serves the requests of each core once its modules are initialized, in a program that serves. The process
    /// ends with the code that it gives.
    pub serve: Option<fn() -> Serving>,
    /// What the project sets.
    pub settings: Settings,
    /// Whether the program only checks its configuration, which it says without the notes of the runtime.
    pub is_check: bool,
}

/// A server that runs, with the exit code that it ends with.
pub type Serving = Pin<Box<dyn Future<Output = i32>>>;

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
    /// The licenses: `--rt-licenses`.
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

/// The exit code of a process whose hooks of the end failed.
#[cfg(target_os = "linux")]
const HOOK_EXIT_CODE: i32 = 1;

/// The variable that asks for the figures of the heap of each core when it ends.
#[cfg(target_os = "linux")]
const STATS_VARIABLE: &str = "RT_GC_STATS";

#[cfg(target_os = "linux")]
fn write_stats(core: crate::CoreId) {
    let stats = rt_gc::Heap::stats();
    eprintln!(
        "rt-gc: core={} allocated_bytes={} heap_bytes={} live_bytes={} minor={} major={}",
        core.0,
        stats.allocated_bytes,
        stats.heap_bytes,
        stats.live_bytes,
        stats.minor_collections,
        stats.major_collections,
    );
}

/// The module bindings of the program, for the start hook of each core.
#[cfg(target_os = "linux")]
static ROOTS: OnceLock<rt_gc::roots::RootSource> = OnceLock::new();

/// Gives the runtime the locales and the time zones of the executable.
#[cfg(target_os = "linux")]
fn use_sections(image: &Image) {
    if !image.locales.is_empty() {
        rt_abi::intl_entry::set_section(image.locales);
    }
    if !image.zones.is_empty() {
        rt_abi::time_entry::set_zones(image.zones);
    }
}

/// Runs the program and gives the exit code of the process. The modules are initialized once on each core, with its heap
/// ready. Then it answers requests, if it is an application, or goes on until its last timer and its last operation end.
#[cfg(target_os = "linux")]
#[must_use]
pub fn run(image: Image, program: Program) -> i32 {
    if let Some(text) = Text::asked(arguments()) {
        return print(text, image.manifest);
    }
    rt_gc::TypeInfo::register_table(image.types);
    use_sections(&image);
    let _ = ROOTS.set(program.roots);
    match program.settings.heap() {
        Ok(params) => crate::memory::set_params(params),
        Err(error) => {
            eprintln!("error: {error}");
            return CONFIGURATION_EXIT_CODE;
        }
    }
    crate::log::set_settings(program.settings);
    crate::use_collector();
    crate::on_core_start(|_| {
        if let Some(&roots) = ROOTS.get() {
            rt_gc::Heap::add_root_source(roots);
        }
    });
    crate::signals::set_delay(program.settings.time("shutdown.delay").unwrap_or_default());
    app::follow_reloads();
    let code = match program.settings.runtime(crate::Runtime::builder().quiet(program.is_check)).build() {
        Ok(runtime) => runtime.run(move |core| on_core(core, program)),
        Err(error) => {
            eprintln!("error: {error}");
            CONFIGURATION_EXIT_CODE
        }
    };
    crate::log::finish();
    code
}

/// What each core does with the program, from the initialization of its modules to the hooks of its end, and its exit code.
#[cfg(target_os = "linux")]
async fn on_core(core: crate::CoreId, program: Program) -> i32 {
    match crate::turn(crate::Owner::CORE, program.initialize).await {
        Ok(Some(started)) => wait_for_modules(started, &program).await,
        Ok(None) => {}
        Err(failure) => rt_abi::fail::end_uncaught(&failure.to_string()),
    }
    rt_abi::smp_entry::started(crate::turns::run_microtasks);
    // What ended before its modules did has nothing to serve.
    let status = if app::phase() >= app::Phase::Draining {
        0
    } else if let Some(serve) = program.serve {
        app::configure(program.settings.migrations()).await;
        serve().await
    } else {
        app::start_hooks().await;
        until_the_end(program.settings.drain()).await;
        0
    };
    let went_well = app::stop_hooks(program.settings.drain()).await;
    if std::env::var_os(STATS_VARIABLE).is_some_and(|value| value == "1") {
        write_stats(core);
    }
    if status == 0 && !went_well { HOOK_EXIT_CODE } else { status }
}

/// Waits for the modules that wait. When the process has to end before, a server does not wait for them, as it does not for
/// the hooks of its start; in another program, whose work may be there, no timer keeps it, and what is under way has the time
/// of `shutdown.drain`.
#[cfg(target_os = "linux")]
async fn wait_for_modules(started: Settled, program: &Program) {
    let limit = if program.serve.is_some() { std::time::Duration::ZERO } else { program.settings.drain() };
    let modules = async {
        if let Err(rejection) = started.await {
            rt_abi::fail::end_uncaught(&rejection.text());
        }
    };
    let end = async {
        app::ending().await;
        if !limit.is_zero() {
            rest_ends(limit).await;
        }
    };
    first(modules, end).await;
}

/// Waits until the core of a program without a server has nothing to do. When the process has to end before, no timer
/// keeps it, as one that repeats would for ever, and what is under way has `limit` to end.
#[cfg(target_os = "linux")]
async fn until_the_end(limit: std::time::Duration) {
    if first(work_ends(true), app::ending()).await {
        return;
    }
    rest_ends(limit).await;
}

/// Waits until what is under way on the core ends, without its timers, and no more than `limit`.
#[cfg(target_os = "linux")]
pub async fn rest_ends(limit: std::time::Duration) {
    let mut alarm = crate::Alarm::default();
    alarm.set(limit);
    first(work_ends(false), std::future::poll_fn(|context| alarm.poll_rung(context))).await;
}

/// Waits for `one` or for `other`; whether `one` ended.
#[cfg(target_os = "linux")]
async fn first(one: impl Future<Output = ()>, other: impl Future<Output = ()>) -> bool {
    use std::task::Poll;
    let (mut one, mut other) = (std::pin::pin!(one), std::pin::pin!(other));
    std::future::poll_fn(|context| match one.as_mut().poll(context) {
        Poll::Ready(()) => Poll::Ready(true),
        Poll::Pending => other.as_mut().poll(context).map(|()| false),
    })
    .await
}

/// Waits until the core has no slow work that something waits for, no operation of a native module, no job of a crate, no
/// answer to come from another core and, unless `has_timers` says that they do not count, no timer that may still run a
/// callback.
#[cfg(target_os = "linux")]
pub async fn work_ends(has_timers: bool) {
    use rt_abi::{calls, ffi_entry, jobs, smp_entry, timers};
    let is_idle = || {
        (!has_timers || timers::is_idle())
            && jobs::is_idle()
            && calls::is_idle()
            && ffi_entry::is_idle()
            && smp_entry::is_idle()
    };
    // What goes on after any of them may start another one, and so may a callback that yielded.
    while !is_idle() || crate::Owner::CORE.is_parked() {
        if has_timers {
            timers::Idle.await;
        }
        jobs::Idle.await;
        calls::Idle.await;
        ffi_entry::Idle.await;
        smp_entry::Idle.await;
        crate::Owner::CORE.free().await;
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
