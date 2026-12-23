//! How the process ends (010 T016, 011 FR-012, FR-016): each case runs in a process of its own, this same executable
//! with the name of the case, and the test looks at its exit code and at what it wrote. The arena check is on in every
//! build, so the same cases run in release builds.

mod common;

use std::process::{Command, Output, exit};

use common::Core;
use rt_abi::entry::{
    rt_alloc_arena, rt_alloc_heap, rt_arena_violation, rt_promise_new, rt_promise_reject, rt_write_barrier,
};
use rt_abi::fail::{EXIT_ABORT, EXIT_OUT_OF_MEMORY, set_end};
use rt_abi::object::kind;
use rt_abi::weak_entry::rt_weak_new;
use rt_gc::{Arena, GcParams, TypeInfo};

const NODE: u32 = 270;
const PROMISE: u32 = 271;

fn end(message: &str, code: i32) -> ! {
    eprintln!("{message}");
    exit(code)
}

/// A program whose escape analysis was wrong: it stores an object of the request in a global one.
fn arena_store() {
    let _core = Core::start();
    TypeInfo::register(NODE, 16, &[8]);
    // SAFETY: nodes with one pointer at byte 8.
    unsafe {
        let global = rt_alloc_heap(NODE, 16);
        let _request = Arena::enter();
        let local = rt_alloc_arena(NODE, 16);
        rt_write_barrier(global, global.add(8).cast::<std::ffi::c_void>().cast(), local);
    }
}

/// The same with a promise that outlives the request.
fn arena_reason() {
    let _core = Core::start();
    TypeInfo::register(PROMISE, 32, &[16, 24]);
    // SAFETY: a promise, and an object of the arena in place of its error.
    unsafe {
        let shared = rt_promise_new(PROMISE, 0);
        let _request = Arena::enter();
        rt_promise_reject(shared, rt_alloc_arena(kind::RAW, 16));
    }
}

/// The same with the target of a weak reference.
fn arena_target() {
    let _core = Core::start();
    let _request = Arena::enter();
    // SAFETY: an object of the arena, bytes of the heap and no notice.
    unsafe {
        let held = rt_alloc_heap(kind::RAW, 16);
        rt_weak_new(rt_alloc_arena(kind::RAW, 16), held, std::ptr::null_mut());
    }
}

fn out_of_memory() {
    let _core = Core::with(1 << 20, GcParams::default());
    // SAFETY: bytes.
    unsafe { rt_alloc_heap(kind::RAW, 2 << 20) };
}

fn violation() {
    rt_arena_violation(3, 7);
}

/// The name of a case, whether it says how the process ends, what it runs, its exit code and what it writes.
type Case = (&'static str, bool, fn(), Option<i32>, &'static str);

const CASES: [Case; 6] = [
    ("arena-store", true, arena_store, Some(EXIT_ABORT), "rt: arena pointer stored in heap: an object of type 270 in"),
    ("arena-reason", true, arena_reason, Some(EXIT_ABORT), "an object of type 1 in one of type 271"),
    ("arena-target", true, arena_target, Some(EXIT_ABORT), "an object of type 1 in one of type 13"),
    ("out-of-memory", true, out_of_memory, Some(EXIT_OUT_OF_MEMORY), "rt: core 0: ERR_OUT_OF_MEMORY: the core has no"),
    ("violation", true, violation, Some(EXIT_ABORT), "an object of type 7 in one of type 3"),
    // Without a runtime that says how to end, the process still ends, by a signal.
    ("no-runtime", false, violation, None, "an object of type 7 in one of type 3"),
];

fn run(case: &str) -> Output {
    let program = std::env::current_exe().expect("this executable");
    Command::new(program).arg(case).output().expect("the case runs")
}

fn main() {
    let argument = std::env::args().nth(1).unwrap_or_default();
    if let Some((_, with_end, f, ..)) = CASES.iter().find(|(name, ..)| *name == argument) {
        if *with_end {
            set_end(end);
        }
        f();
        return;
    }
    for (name, _, _, code, message) in CASES {
        let output = run(name);
        let written = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), code, "{name}: {written}");
        assert!(written.contains(message), "{name}: {written}");
        println!("test {name} ... ok");
    }
}
