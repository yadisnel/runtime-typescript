//! The calls to the kernel of [`super::confine`].

use std::ffi::{c_int, c_long, c_ulong, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::mem::offset_of;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::OnceLock;

use super::filter::{Instruction, Machine, filter};
use super::{Allowed, Denied};

const MACHINE: Machine = if cfg!(target_arch = "x86_64") { Machine::X64 } else { Machine::Arm64 };

const PRCTL_NO_NEW_PRIVILEGES: c_int = 38;
const SYS_SECCOMP: c_long = if cfg!(target_arch = "x86_64") { 317 } else { 277 };
const SECCOMP_SET_MODE_FILTER: c_long = 1;
const SYS_CLOSE_RANGE: c_long = 436;
const SYS_LANDLOCK_CREATE_RULESET: c_long = 444;
const SYS_LANDLOCK_ADD_RULE: c_long = 445;
const SYS_LANDLOCK_RESTRICT_SELF: c_long = 446;
const LANDLOCK_CREATE_RULESET_VERSION: c_long = 1;
const LANDLOCK_RULE_PATH_BENEATH: c_long = 1;
const READ_FILE: u64 = 1 << 2;
const READ_DIR: u64 = 1 << 3;
/// The rights on files that each version of Landlock added to those before it: the first has 13, the second the links
/// between folders, the third `truncate` and the fifth the commands of devices.
const RIGHTS: [(c_long, u32); 4] = [(1, 13), (2, 14), (3, 15), (5, 16)];
const O_PATH: c_int = 0o10_000_000;
const RLIMIT_AS: c_int = 9;
const RLIMIT_CORE: c_int = 4;
const SIGSYS: c_int = 31;
const SA_SIGINFO: c_int = 4;

#[repr(C)]
struct SignalAction {
    handler: usize,
    mask: [u64; 16],
    flags: c_int,
    restorer: usize,
}

/// The start of `siginfo_t`.
#[repr(C)]
struct SignalInfo {
    signal: c_int,
    /// The low half of what the filter answered.
    errno: c_int,
}

#[repr(C)]
struct Limit {
    soft: u64,
    hard: u64,
}

/// `struct sock_fprog`.
#[repr(C)]
struct FilterProgram {
    length: u16,
    instructions: *const Instruction,
}

/// `struct landlock_path_beneath_attr`, which has no padding.
#[repr(C, packed)]
struct PathRule {
    allowed: u64,
    parent: c_int,
}

unsafe extern "C" {
    fn syscall(number: c_long, ...) -> c_long;
    fn prctl(option: c_int, ...) -> c_int;
    fn sigaction(signal: c_int, action: *const SignalAction, before: *mut SignalAction) -> c_int;
    fn getrlimit(resource: c_int, limit: *mut Limit) -> c_int;
    fn setrlimit(resource: c_int, limit: *const Limit) -> c_int;
}

/// What ends the process when it asks for something denied.
static ON_DENIED: OnceLock<fn(Denied) -> !> = OnceLock::new();

fn failed(call: &str) -> String {
    format!("`{call}` failed: {}", io::Error::last_os_error())
}

pub(super) fn confine(allowed: &Allowed, denied: fn(Denied) -> !) -> Result<(), String> {
    ON_DENIED.set(denied).map_err(|_| "the process is confined already".to_owned())?;
    close_open()?;
    // A core dump would write the memory of the process in a file.
    limit(RLIMIT_CORE, 0)?;
    limit(RLIMIT_AS, allowed.memory)?;
    // SAFETY: a call that takes numbers.
    if unsafe { prctl(PRCTL_NO_NEW_PRIVILEGES, 1 as c_ulong, 0 as c_ulong, 0 as c_ulong, 0 as c_ulong) } != 0 {
        return Err(failed("prctl"));
    }
    close_files(allowed)?;
    catch_denied()?;
    close_calls()
}

/// Closes the files that the process has but its three streams, as those that it got from the program that started it:
/// the rules are only for the ones that it opens later.
fn close_open() -> Result<(), String> {
    const FIRST: c_long = 3;
    // SAFETY: a call that takes numbers. The caller of `confine` uses none of its files afterwards.
    let closed = unsafe { syscall(SYS_CLOSE_RANGE, FIRST, c_long::from(u32::MAX), 0 as c_long) };
    if closed == 0 { Ok(()) } else { Err(failed("close_range")) }
}

/// Lowers a limit of the process to `value`.
fn limit(resource: c_int, value: u64) -> Result<(), String> {
    let mut now = Limit { soft: 0, hard: 0 };
    // SAFETY: the structure of the call.
    if unsafe { getrlimit(resource, &raw mut now) } != 0 {
        return Err(failed("getrlimit"));
    }
    let value = value.min(now.hard);
    let next = Limit { soft: value, hard: value };
    // SAFETY: the structure of the call.
    if unsafe { setrlimit(resource, &raw const next) } == 0 { Ok(()) } else { Err(failed("setrlimit")) }
}

/// The rights that the version `version` of Landlock knows, one bit for each.
fn rights(version: c_long) -> u64 {
    let known = RIGHTS.iter().rev().find(|(first, _)| *first <= version);
    known.map_or(0, |(_, count)| (1 << count) - 1)
}

/// Leaves the process the files and the folders of `allowed`.
fn close_files(allowed: &Allowed) -> Result<(), String> {
    // SAFETY: a call that takes no structure and gives the version.
    let version = unsafe {
        syscall(SYS_LANDLOCK_CREATE_RULESET, std::ptr::null::<c_void>(), 0_usize, LANDLOCK_CREATE_RULESET_VERSION)
    };
    if version < 1 {
        return Err(format!("the kernel has no Landlock: {}", io::Error::last_os_error()));
    }
    let handled = rights(version);
    // SAFETY: the first field of `struct landlock_ruleset_attr` with its size: a kernel takes the structure without the
    // fields of later versions.
    let rules = unsafe { syscall(SYS_LANDLOCK_CREATE_RULESET, &raw const handled, size_of::<u64>(), 0 as c_long) };
    let rules = c_int::try_from(rules).ok().filter(|rules| *rules >= 0);
    let rules = rules.ok_or_else(|| failed("landlock_create_ruleset"))?;
    // SAFETY: the descriptor that the kernel has just given.
    let rules = unsafe { OwnedFd::from_raw_fd(rules) };
    let files = allowed.files.iter().map(|path| (path, READ_FILE));
    for (path, right) in files.chain(allowed.folders.iter().map(|path| (path, READ_DIR))) {
        add(&rules, path, right)?;
    }
    // SAFETY: the descriptor of the rules.
    if unsafe { syscall(SYS_LANDLOCK_RESTRICT_SELF, rules.as_raw_fd(), 0 as c_long) } != 0 {
        return Err(failed("landlock_restrict_self"));
    }
    Ok(())
}

/// Lets the process have `allowed` on what is at `path` and below it.
fn add(rules: &OwnedFd, path: &Path, allowed: u64) -> Result<(), String> {
    let opened: io::Result<File> = OpenOptions::new().read(true).custom_flags(O_PATH).open(path);
    let opened = opened.map_err(|error| format!("cannot open `{}`: {error}", path.display()))?;
    let rule = PathRule { allowed, parent: opened.as_raw_fd() };
    let (rules, kind) = (rules.as_raw_fd(), LANDLOCK_RULE_PATH_BENEATH);
    // SAFETY: the structure of this kind of rule, whose descriptor stays open during the call.
    let added = unsafe { syscall(SYS_LANDLOCK_ADD_RULE, rules, kind, &raw const rule, 0 as c_long) };
    if added == 0 { Ok(()) } else { Err(failed("landlock_add_rule")) }
}

extern "C" fn on_signal(_: c_int, info: *const SignalInfo, _: *mut c_void) {
    // SAFETY: the kernel gives the handler its information.
    let number = unsafe { info.byte_add(offset_of!(SignalInfo, errno)).cast::<c_int>().read() };
    // The signal is of a call that this thread made, so nothing else of the thread is half done.
    if let (Some(end), Some(denied)) = (ON_DENIED.get(), Denied::from_number(number)) {
        end(denied);
    }
    std::process::abort();
}

fn catch_denied() -> Result<(), String> {
    let handler = (on_signal as *const ()).expose_provenance();
    let action = SignalAction { handler, mask: [0; 16], flags: SA_SIGINFO, restorer: 0 };
    // SAFETY: the structure of the C library, with a function of the type that `SA_SIGINFO` asks for.
    let set = unsafe { sigaction(SIGSYS, &raw const action, std::ptr::null_mut()) };
    if set == 0 { Ok(()) } else { Err(failed("sigaction")) }
}

/// Leaves the process the calls that the filter lets through.
fn close_calls() -> Result<(), String> {
    let filter = filter(MACHINE, std::process::id());
    let length = u16::try_from(filter.len()).map_err(|_| "the filter is too long".to_owned())?;
    let program = FilterProgram { length, instructions: filter.as_ptr() };
    // SAFETY: the kernel copies the program, which lives until the call ends.
    let set = unsafe { syscall(SYS_SECCOMP, SECCOMP_SET_MODE_FILTER, 0 as c_long, &raw const program) };
    if set == 0 { Ok(()) } else { Err(format!("the kernel has no seccomp filters: {}", io::Error::last_os_error())) }
}
