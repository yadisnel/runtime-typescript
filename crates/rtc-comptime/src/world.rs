//! What the closures of `comptime` find while the build runs them: a clock that stands still, the same random
//! numbers in every build, and the files that `[comptime] read` declares.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use rt_abi::calls::{Asked, Module, set_guard};
use rt_abi::comptime_entry::{Form, set_comptime_read};
use rt_abi::date_entry::set_clock;
use rt_abi::log_entry::{self, Destination, Host};
use rt_abi::math_entry::set_random_seed;
use rt_abi::smp_entry;
use rt_abi::time_entry::{Clocks, set_clocks};
use rtc_codegen_harness::is_of_files;

use crate::declared::{is_declared, is_listed, names};
use crate::worker::{Reason, stop};

/// The seed of `Math.random` at the start of each call.
const SEED: u64 = 0;
/// The nanoseconds of a millisecond.
const NANOSECONDS: i64 = 1_000_000;
/// The operations of `rt:fs` that change nothing, by their numbers in `std/fs/calls.ts`: the folder of the process, the
/// reads, the walks of a folder and what is known of a path.
const FILE_READS: [i64; 10] = [0, 1, 3, 4, 5, 6, 7, 8, 14, 15];
/// What separates the names of a folder, which no name has.
const SEPARATOR: &str = "/";

/// What the build gives to a worker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    /// The folder of the `rt.toml` of the code with the calls.
    pub root: PathBuf,
    /// Its `[comptime] read`.
    pub patterns: Vec<String>,
    /// `SOURCE_DATE_EPOCH` in milliseconds.
    pub time: Option<i64>,
}

/// Something that a closure asked for and does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Denied {
    /// A path that is not declared.
    Read(String),
    /// A change in the files.
    Write,
    /// The network.
    Network,
    /// Another process.
    Process,
    /// The time, which the build was not given.
    Clock,
}

/// A read of a closure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The path, from the folder of the `rt.toml`.
    pub path: String,
    /// Whether the names of a folder were read, and not the bytes of a file.
    pub is_folder: bool,
    /// The hash of what it gave; none when nothing could be read.
    pub hash: Option<[u8; 32]>,
}

static WORLD: OnceLock<World> = OnceLock::new();
/// The hash of what each path gave, by whether the names of a folder were read and the path.
type Reads = BTreeMap<(bool, String), Option<[u8; 32]>>;

static READS: Mutex<Reads> = Mutex::new(BTreeMap::new());

/// Makes `world` that of this process, which has no other.
///
/// # Panics
///
/// When the process has one already.
pub(crate) fn enter(world: World) {
    assert!(WORLD.set(world).is_ok(), "the process runs one worker");
    set_clock(clock);
    log_entry::set_host(LOG);
    smp_entry::set_host(CORE);
    set_clocks(Clocks { now: nanoseconds, monotonic: stopped });
    set_comptime_read(read);
    set_guard(guard);
}

/// Starts the random numbers again, so those of a call do not depend on the calls before it.
pub(crate) fn seed() {
    set_random_seed(SEED);
}

/// What was read until now, once for each path.
pub(crate) fn reads() -> Vec<Read> {
    let reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads
        .iter()
        .map(|((is_folder, path), hash)| Read { path: path.clone(), is_folder: *is_folder, hash: *hash })
        .collect()
}

/// The only core, so there is no other one to send anything to.
const CORE: smp_entry::Host = smp_entry::Host { id: || 0, count: || 1, send: |_, _| {} };

/// The log of a closure goes with what its build says, and nothing of the machine changes it.
const LOG: Host = Host {
    write: log,
    open: |to, _| match to {
        Destination::File { .. } => stop(Reason::Denied(Denied::Write)),
        Destination::Stdout | Destination::Stderr => Ok(()),
    },
    end: end_log,
    setting: |_| None,
    dropped: || 0,
};

fn log(line: &str) {
    // A reader that is gone reads nothing.
    let _ = io::stderr().lock().write_all(line.as_bytes());
}

fn end_log(line: &str) {
    log(line);
    stop(Reason::Broken(line.trim_end().to_owned()));
}

fn clock() -> i64 {
    WORLD.get().and_then(|world| world.time).unwrap_or_else(|| stop(Reason::Denied(Denied::Clock)))
}

/// The clock in nanoseconds, as `rt:time` reads it.
fn nanoseconds() -> i64 {
    clock().saturating_mul(NANOSECONDS)
}

/// The clock that never goes back, which is no date: it stands still, so no time goes by for a closure in any build.
fn stopped() -> i64 {
    0
}

/// Stops the build at an operation of the library that a worker does not have. One that reads a declared path goes on: it
/// gives a promise, for which no closure can wait.
fn guard(module: &'static Module, asked: &Asked) {
    if !is_of_files(module) {
        stop(Reason::Denied(Denied::Network));
    }
    if !FILE_READS.contains(&asked.operation) {
        stop(Reason::Denied(Denied::Write));
    }
    let path = asked.texts.first().map_or(".", String::as_str);
    let declares = |world: &World| is_declared(&world.patterns, path) || is_listed(&world.patterns, path);
    if !WORLD.get().is_some_and(declares) {
        stop(Reason::Denied(Denied::Read(path.to_owned())));
    }
}

fn read(path: &str, form: Form) -> io::Result<Vec<u8>> {
    let is_folder = form == Form::Names;
    let world = WORLD.get().ok_or(io::ErrorKind::NotFound)?;
    let is_right = if is_folder { is_listed } else { is_declared };
    if !is_right(&world.patterns, path) {
        stop(Reason::Denied(Denied::Read(path.to_owned())));
    }
    let given = look(&world.root, &world.patterns, path, is_folder);
    if given.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied) {
        stop(Reason::Denied(Denied::Read(path.to_owned())));
    }
    let hash = given.as_ref().ok().map(|bytes| rt_blake3::hash(bytes));
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads.insert((is_folder, path.to_owned()), hash);
    given
}

/// The bytes of the file at `path` of `root`, or the names of the folder there that `patterns` let know.
fn look(root: &Path, patterns: &[String], path: &str, is_folder: bool) -> io::Result<Vec<u8>> {
    if !is_folder {
        return fs::read(root.join(path));
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join(path))? {
        // A name that is not text cannot be asked for.
        let Ok(name) = entry?.file_name().into_string() else { continue };
        let inside = format!("{path}/{name}");
        if is_declared(patterns, &inside) || is_listed(patterns, &inside) {
            found.push(name);
        }
    }
    found.sort_unstable();
    Ok(found.join(SEPARATOR).into_bytes())
}

/// Whether `read` would give the same now.
#[must_use]
pub fn is_same(world: &World, read: &Read) -> bool {
    let now = look(&world.root, &world.patterns, &read.path, read.is_folder);
    now.ok().map(|bytes| rt_blake3::hash(&bytes)) == read.hash
}

/// The files and the folders of a project that its patterns declare, with their paths in the system. What a link leads to
/// outside the folder of the project is none of them.
#[must_use]
pub fn declared_paths(world: &World) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Ok(root) = world.root.canonicalize() else { return Default::default() };
    let mut found = (Vec::new(), Vec::new());
    if world.patterns.iter().any(|pattern| names(pattern).is_some_and(|names| !names.is_empty())) {
        walk(&root, "", &world.patterns, &mut found);
    }
    found
}

fn walk(root: &Path, folder: &str, patterns: &[String], found: &mut (Vec<PathBuf>, Vec<PathBuf>)) {
    let place = root.join(folder);
    found.1.push(place.clone());
    let entries = fs::read_dir(&place).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries.filter_map(|entry| entry.file_name().into_string().ok()).collect();
    names.sort_unstable();
    for name in names {
        let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
        let Ok(real) = root.join(&path).canonicalize() else { continue };
        let is_link = real != root.join(&path);
        if is_link && !real.starts_with(root) {
            continue;
        }
        // A link to a folder may lead to one that holds it.
        if real.is_dir() && !is_link && is_listed(patterns, &path) {
            walk(root, &path, patterns, found);
        } else if real.is_file() && is_declared(patterns, &path) {
            found.0.push(real);
        }
    }
}
