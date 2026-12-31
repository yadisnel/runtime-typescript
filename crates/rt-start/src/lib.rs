//! The startup object of the executables of rt: `librt_runtime.a` of the toolchain is this crate with
//! everything it uses. It installs the allocator of the engine, and its `main` gives `rt-runtime` the arguments, the
//! sections that the linker joined and the function that initializes the modules. It holds `unsafe` because it takes
//! from C and from the linker what Rust cannot check; what to do with it is in `rt_runtime::start`.

#![cfg(target_os = "linux")]

mod heap;
mod process;
mod profile;

use std::ffi::{CStr, OsStr, OsString, c_char, c_int, c_void};
use std::net::{IpAddr, SocketAddr};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::Once;

use rt_abi::fail::end_uncaught;
use rt_abi::settled::Settled;
use rt_gc::roots::Roots;
use rt_runtime::app;
use rt_runtime::settings::Settings;
use rt_runtime::start::{self, Image, Program, Serving};
use rt_std_assets::embedded::{Assets, Content};
use rt_std_http::address;
use rt_std_http::ahead_calls::{self, Own};
use rt_std_http::assets::ServedAssets;
use rt_std_http::dev::{self, Dev};
use rt_std_http::fetch_bridge::{self, Inspectors, Later, Limits, Options, Protocol};
use rt_std_http::health::Health;
use rt_std_http::https::{self, HTTPS_PORT, Https, Served};
use rt_std_http::request_log::{RequestLog, are_levels};
use rt_std_http::routing::Routing;
use rt_std_http::security::Security;
use rt_std_http::sender::Proxies;
use rt_std_http::servers::{self, Base};
use rt_std_http::stills;
use rt_std_lang::regexp;

rt_runtime::use_engine_allocator!();

/// The exit code when the server cannot listen (`EX_CONFIG` of `sysexits.h`).
const CONFIGURATION_EXIT_CODE: i32 = 78;
/// The variable with the levels of the log.
const LEVELS_VARIABLE: &str = "RT_LOG";
/// The option that checks the configuration and starts nothing.
const CHECK: &str = "--check-config";
/// `SIGPIPE` of `<signal.h>`.
const SIGPIPE: c_int = 13;
/// `SIG_IGN` of `<signal.h>`.
const SIG_IGN: usize = 1;

unsafe extern "C" {
    #[link_name = "__start_.rt_manifest"]
    static MANIFEST_START: u8;
    #[link_name = "__stop_.rt_manifest"]
    static MANIFEST_STOP: u8;
    #[link_name = "__start_.rt_types"]
    static TYPES_START: u32;
    #[link_name = "__stop_.rt_types"]
    static TYPES_STOP: u32;
    #[link_name = "__start_.rt_locales"]
    static LOCALES_START: u8;
    #[link_name = "__stop_.rt_locales"]
    static LOCALES_STOP: u8;
    #[link_name = "__start_.rt_assets"]
    static ASSETS_START: u8;
    #[link_name = "__stop_.rt_assets"]
    static ASSETS_STOP: u8;
    #[link_name = "__start_.rt_pages"]
    static PAGES_START: u8;
    #[link_name = "__stop_.rt_pages"]
    static PAGES_STOP: u8;
    #[link_name = "__start_.rt_zones"]
    static ZONES_START: u8;
    #[link_name = "__stop_.rt_zones"]
    static ZONES_STOP: u8;
    /// The table of lines, which every program has.
    static rt_program_lines: u8;
    /// Defined by the program object: the function that answers a request, in a program that serves.
    static rt_program_handler: Option<extern "C-unwind" fn() -> *mut u8>;
    /// Defined by the program object: what the project sets, as a C string.
    static rt_program_settings: c_char;

    fn signal(number: c_int, handler: usize) -> usize;
}

unsafe extern "C-unwind" {
    /// Defined by the program object: runs the initializers of the modules, in order, and gives the promise of those that
    /// wait, or null.
    safe fn rt_program_init() -> *mut u8;
}

unsafe extern "C" {
    /// Defined by the program object: `ProgramRoots` of `rt-gc`.
    fn rt_program_roots(visit: extern "C" fn(*mut c_void, *mut c_void, u8), context: *mut c_void);
}

fn initialize() -> Option<Settled> {
    let promise = NonNull::new(rt_program_init())?;
    // SAFETY: the promise of `rt:start#@init`, which is in the heap and has just been made.
    let settled = unsafe { Settled::new(promise) };
    Some(settled.unwrap_or_else(|_| end_uncaught("there is no memory to wait for the modules")))
}

/// Starts the `fetch` of the program for the request that the server has just given. The reply comes on its own, so the
/// promise is of no use here.
fn handle() {
    // SAFETY: a constant of the program object.
    if let Some(handler) = unsafe { rt_program_handler } {
        handler();
    }
}

/// What the project sets for the program.
fn settings() -> Settings {
    // SAFETY: a C string of the program object, which is there until the end.
    let text: &'static CStr = unsafe { CStr::from_ptr(&raw const rt_program_settings) };
    Settings(text.to_str().unwrap_or_default())
}

/// What the heaps of the cores hold.
fn heaps() -> Later<Vec<u8>> {
    heap::heaps(settings())
}

/// Where the project says that the server listens, or `rt dev` with `--host`.
fn configured(settings: Settings, asked: Option<IpAddr>) -> SocketAddr {
    let host = asked.or_else(|| settings.value("server.hostname")).unwrap_or(address::DEFAULT.ip());
    // A domain with a certificate from an authority needs no other setting.
    let has_authority = !is_of_dev(settings) && settings.text("tls.mode") == Some("auto");
    let usual = if has_authority { HTTPS_PORT } else { address::DEFAULT.port() };
    SocketAddr::new(host, settings.value("server.port").unwrap_or(usual))
}

fn is_development(settings: Settings) -> bool {
    settings.text("build.mode") == Some("development")
}

/// A variable of `rt dev`, which an executable for production does not look at.
fn variable_of_dev(settings: Settings, name: &str) -> Option<String> {
    if is_development(settings) { std::env::var(name).ok() } else { None }
}

/// Whether `rt dev` started this process. An executable of `rt build` for development is one like any other.
fn is_of_dev(settings: Settings) -> bool {
    variable_of_dev(settings, dev::SOCKET_VARIABLE).is_some_and(|socket| !socket.is_empty())
}

/// The certificate of the server; `rt dev` serves plain HTTP.
fn https(settings: Settings) -> Result<Option<&'static Served>, String> {
    if is_of_dev(settings) { Ok(None) } else { https::served(|key| settings.text(key)) }
}

/// The section with the files that the program serves, and the folder with those that are not in the executable.
fn files() -> (&'static [u8], PathBuf) {
    // SAFETY: the linker defines both as the limits of a read-only section, or as the same address when there is none.
    let section = unsafe { between(&raw const ASSETS_START, &raw const ASSETS_STOP) };
    let mut folder = std::env::current_exe().unwrap_or_default().into_os_string();
    folder.push(".assets");
    (section, folder.into())
}

fn assets() -> ServedAssets {
    let (section, folder) = files();
    ServedAssets::new(section, folder)
}

/// The files that a program of tests gives to its own requests.
fn own_files() -> Own {
    let settings = settings();
    let Limits { request_ms, .. } = Limits::of(|key| settings.value(key));
    Own { assets: assets(), routing: Routing::of(|key| settings.text(key)), request_ms }
}

/// The bytes of a file of the program by the address that its import gives.
fn own_file(address: &str) -> Option<Vec<u8>> {
    let (_, name) = address.split_once(rt_std_assets::serve::FOLDER)?;
    let (section, folder) = files();
    let asset = Assets::of(section)?.find(name)?;
    match asset.plain {
        Content::Held(bytes) => Some(bytes.to_vec()),
        Content::OnDisk(_) => std::fs::read(folder.join(asset.name)).ok(),
    }
}

/// Gives the server the pages that the build made.
fn set_pages() {
    // SAFETY: the same as those of the assets.
    stills::set_section(unsafe { between(&raw const PAGES_START, &raw const PAGES_STOP) });
}

/// How the servers of the program serve their connections.
fn options() -> Result<Options, String> {
    set_pages();
    let settings = settings();
    let limits = Limits::of(|key| settings.value(key));
    let routing = Routing::of(|key| settings.text(key));
    let is_development = is_development(settings);
    let dev = Dev::of(|name| variable_of_dev(settings, name));
    let proxies = Proxies::read(settings.text("server.trust_proxy").unwrap_or_default());
    let health = Health::of(|key| settings.text(key));
    let security = Security::of(|key| settings.text(key));
    let levels = std::env::var(LEVELS_VARIABLE).unwrap_or_default();
    WARNED.call_once(|| warn(&security, &levels));
    Ok(Options {
        handler: handle,
        protocol: Some(Protocol::Http1),
        https: https(settings)?,
        tls: None,
        server: None,
        redirects: None,
        limits,
        shows_errors: is_development,
        assets: assets(),
        routing,
        proxies,
        health,
        inspectors: Inspectors { profile: profile::profile, heap: heaps },
        dev,
        security,
        log: RequestLog::of(|key| settings.text(key), Some(&levels)),
    })
}

/// Where a server of the program listens that says no other place.
fn place_of_server() -> Result<SocketAddr, String> {
    let settings = settings();
    let asked = variable_of_dev(settings, dev::HOST_VARIABLE).and_then(|host| host.parse().ok());
    address_of(settings, asked)
}

/// Serves the application of the program, or the ones that its code gives to `serve`.
async fn served() -> Result<(), String> {
    let options = options()?;
    if settings().value("server.in_code") == Some(true) {
        servers::serve_in_code(options).await;
        return Ok(());
    }
    let address = place_of_server()?;
    let ended = fetch_bridge::serve(address, options).await;
    ended.map_err(|error| format!("the server cannot listen on {address}: {error}"))
}

fn serve() -> Serving {
    Box::pin(async {
        let Err(error) = served().await else { return 0 };
        FAILED.call_once(|| eprintln!("error: {error}"));
        CONFIGURATION_EXIT_CODE
    })
}

/// Every core reads the same settings, so one of them says what is wrong for all.
static WARNED: Once = Once::new();
static FAILED: Once = Once::new();

/// Tells of the protections that the project turns off and of the `levels` that are none.
fn warn(security: &Security, levels: &str) {
    for key in security.disabled() {
        eprintln!("warning: `{key} = false` in `rt.toml` turns off a protection of the answers");
    }
    if !levels.is_empty() && !are_levels(levels) {
        eprintln!("warning: `{LEVELS_VARIABLE}` has a word that is no level of the log: {levels}");
    }
}

/// Where the server listens, with the port of the environment when it has one.
fn address_of(settings: Settings, asked: Option<IpAddr>) -> Result<SocketAddr, String> {
    let variable = std::env::var(address::PORT_VARIABLE).ok();
    address::choose(configured(settings, asked), variable.as_deref()).map_err(|error| error.to_string())
}

extern "C" fn report(visit: extern "C" fn(*mut c_void, *mut c_void, u8), context: *mut c_void) {
    // SAFETY: the arguments are the ones that the contract of the program object asks for.
    unsafe { rt_program_roots(visit, context) };
}

fn bindings(roots: &mut Roots<'_>) {
    // SAFETY: the function of the program object, whose bindings are of each core.
    unsafe { roots.program(report) };
}

/// The values between the two symbols that the linker defines for a section.
///
/// # Safety
///
/// Both are the limits of one section of the executable, which nothing writes, that holds values of `T` at its
/// alignment; or they are equal.
unsafe fn between<T>(start: *const T, stop: *const T) -> &'static [T] {
    let len = (stop.addr() - start.addr()) / size_of::<T>();
    if len == 0 {
        return &[];
    }
    // SAFETY: the caller says that `len` values start here, and the sections of an executable are there until the end.
    unsafe { std::slice::from_raw_parts(start, len) }
}

/// The arguments that C gives to `main`.
///
/// # Safety
///
/// `values` has `count` pointers to strings that end in zero.
unsafe fn arguments(count: c_int, values: *const *const c_char) -> Vec<OsString> {
    (0..usize::try_from(count).unwrap_or(0))
        .map(|at| {
            // SAFETY: the caller says that there are `count` strings.
            let text = unsafe { CStr::from_ptr(*values.add(at)) };
            OsStr::from_bytes(text.to_bytes()).to_owned()
        })
        .collect()
}

/// Says what is wrong in what the project and the environment set, all of it, and starts nothing.
fn check(settings: Settings, serves: bool) -> c_int {
    let wrong = [
        settings.heap().err().map(|error| error.to_string()),
        settings.runtime(rt_runtime::Runtime::builder()).build().err().map(|error| error.to_string()),
        serves.then(|| address_of(settings, None)).and_then(Result::err),
        serves.then(|| Https::of(|key| settings.text(key))).and_then(Result::err),
    ];
    let wrong: Vec<String> = wrong.into_iter().flatten().collect();
    for error in &wrong {
        eprintln!("error: {error}");
    }
    if wrong.is_empty() { 0 } else { CONFIGURATION_EXIT_CODE }
}

/// What a program that checks its configuration does in the place of serving: `defineConfig` has ended it before, unless
/// its modules define no settings this time.
fn is_right() -> Serving {
    println!("the configuration is right");
    Box::pin(async { 0 })
}

/// Keeps the arguments of the process. One that serves takes with `--handover` the listeners of the process before,
/// and one of `rt dev` those that its variable says; for another program the option is one more of its
/// arguments.
fn place(given: Vec<OsString>, serves: bool) -> Result<(), String> {
    if !serves {
        start::set_arguments(given);
        return Ok(());
    }
    let (own, path) = app::handover_of(given).map_err(|error| error.to_string())?;
    start::set_arguments(own);
    let of_dev = || variable_of_dev(settings(), dev::HANDOVER_VARIABLE).map(PathBuf::from);
    let Some(path) = path.or_else(of_dev) else { return Ok(()) };
    let place = path.display().to_string();
    app::take_listeners(path).map_err(|error| format!("the listeners at `{place}` cannot be taken: {error}"))
}

/// The operations of `rt:fs` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_fs_module() -> i64 {
    rt_std_fs::calls::MODULE.address()
}

/// The operations of `rt:sql` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_sql_module() -> i64 {
    rt_std_sql::calls::MODULE.address()
}

/// The operations of `rt:storage` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_storage_module() -> i64 {
    rt_std_storage::calls::MODULE.address()
}

/// The operations of the client of `rt:http` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_http_client_module() -> i64 {
    rt_std_http::client::calls::MODULE.address()
}

/// The operations of `rt:mail` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_mail_module() -> i64 {
    rt_std_mail::calls::MODULE.address()
}

/// The operation of `ImageResponse`, of `rt:ui` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_social_module() -> i64 {
    rt_std_og::calls::set_files(own_file);
    rt_std_og::calls::MODULE.address()
}

/// The operations of `rt:nats` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_nats_module() -> i64 {
    rt_std_nats::calls::MODULE.address()
}

/// The operations of `rt:trace` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_telemetry_module() -> i64 {
    rt_std_telemetry::calls::MODULE.address()
}

/// The operations of `rt:net` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_net_module() -> i64 {
    rt_std_net::calls::MODULE.address()
}

/// The operations of a request of the server (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_request_module() -> i64 {
    rt_std_http::request::MODULE.address()
}

/// The operations of `rt:redis` (`contracts/api-native-modules.md`).
#[unsafe(no_mangle)]
pub extern "C" fn rt_redis_module() -> i64 {
    rt_std_redis::calls::MODULE.address()
}

/// The function that `_start` of the C library calls.
///
/// # Safety
///
/// Only the C library calls it, once, with the arguments of the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(count: c_int, values: *const *const c_char) -> c_int {
    // SAFETY: a constant of the program object.
    let serves = unsafe { rt_program_handler }.is_some();
    // SAFETY: C gives `main` the arguments of the process.
    let given = unsafe { arguments(count, values) };
    let is_check = given.get(1).is_some_and(|first| first == CHECK);
    if is_check {
        let code = check(settings(), serves);
        if code != 0 {
            return code;
        }
        if settings().value("config.defined") != Some(true) {
            println!("the configuration is right");
            return 0;
        }
        // The settings of the program are the same on every core.
        // SAFETY: no other thread exists yet.
        unsafe { std::env::set_var("RT_CORES", "1") };
    }
    // Before the listeners of another process are taken and before the modules run.
    let address = if serves { address_of(settings(), None).map(drop) } else { Ok(()) };
    if let Err(error) = address.and_then(|()| place(given, serves)) {
        eprintln!("error: {error}");
        return CONFIGURATION_EXIT_CODE;
    }
    // The `main` that Rust writes does this for its programs: a write to a closed peer fails with `EPIPE`.
    // SAFETY: no other thread exists yet, and ignoring a signal runs no code.
    unsafe { signal(SIGPIPE, SIG_IGN) };
    // SAFETY: the object `@lines` defines the table, whose bytes stay.
    unsafe { rt_abi::symbolize::set_table(&raw const rt_program_lines) };
    // SAFETY: `rt-link` defines each pair as the limits of a read-only section, or both as the same address when no
    // object has it. `.rt_types` has words of 32 bits aligned to 4 (`contracts/program-object.md`).
    let image = unsafe {
        Image {
            manifest: between(&raw const MANIFEST_START, &raw const MANIFEST_STOP),
            types: between(&raw const TYPES_START, &raw const TYPES_STOP),
            locales: between(&raw const LOCALES_START, &raw const LOCALES_STOP),
            zones: between(&raw const ZONES_START, &raw const ZONES_STOP),
        }
    };
    ahead_calls::set_files(own_files);
    process::install(settings());
    if serves {
        let number = |key: &str| settings().value(key);
        servers::set_base(Base { address: place_of_server, options, number, is_check });
    }
    let serve: Option<fn() -> Serving> = if is_check { Some(is_right) } else { serves.then_some(serve) };
    let settings = settings();
    if let Some(steps) = settings.value("limits.regex_max_steps") {
        regexp::limit_steps(steps);
    }
    if is_development(settings) {
        rt_std_net::allow_unchecked();
    }
    start::run(image, Program { initialize, roots: bindings, serve, settings, is_check })
}
