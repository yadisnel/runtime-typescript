//! The collector on the cores (011 FR-001, FR-006, FR-008, FR-011, FR-012): each core has its own heap; objects that
//! only the native stack holds survive; tasks that run by turns keep their arenas, also when they are cancelled; the
//! idle core collects and finalizers run; without memory the process ends with code 137. One engine per process: the
//! program runs each case in a child with `RT_MEMORY_CASE` set (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::process::Command;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use rt_gc::object::kind;
use rt_gc::{Arena, CollectKind, Heap, TaskKind};
use rt_runtime::{CoreId, Runtime, core_id, spawn, use_collector};

const CASE_VAR: &str = "RT_MEMORY_CASE";
const TASKS: u32 = 20;
static ENDED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static FINALIZED: AtomicU32 = AtomicU32::new(0);
/// The address of the object that each core holds on its stack, and how many were freed while it did.
static HELD: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static FREED_IN_USE: AtomicU32 = AtomicU32::new(0);

fn finalized(_: NonNull<u8>) {
    FINALIZED.fetch_add(1, Ordering::SeqCst);
}

fn released(object: NonNull<u8>) {
    // A collection frees the objects that the core held before.
    if HELD[core_id().0 as usize].load(Ordering::SeqCst) == object.addr().get() {
        FREED_IN_USE.fetch_add(1, Ordering::SeqCst);
    }
}

/// Collects while only the stack of this function holds an object.
#[inline(never)]
fn hold_on_the_stack(core: usize) {
    let object = std::hint::black_box(Heap::alloc(kind::RAW, 64));
    Heap::register_finalizer(object, released);
    HELD[core].store(object.addr().get(), Ordering::SeqCst);
    Heap::collect(CollectKind::Major);
    HELD[core].store(0, Ordering::SeqCst);
    std::hint::black_box(object);
}

async fn sleep(millis: u64) {
    let _ = rt_engine::engine::core::sleep::sleep_steady(Duration::from_millis(millis)).await;
}

/// Allocates in its arena between waits, and checks that it stays in it.
async fn request(core: usize) {
    let first = Arena::alloc(kind::RAW, 64);
    for _ in 0..5 {
        sleep(1).await;
        assert!(Arena::current_holds(first.as_ptr()), "another task's arena is current");
        let _ = Arena::alloc(kind::RAW, 20_000);
    }
    ENDED[core].fetch_add(1, Ordering::SeqCst);
}

async fn healthy(core: CoreId) -> i32 {
    let index = core.0 as usize;
    for _ in 0..TASKS {
        spawn(Arena::run(TaskKind::Request, request(index)));
    }
    Heap::register_finalizer(Heap::alloc(kind::RAW, 48), finalized);
    // More than the threshold of 8 MiB, so that allocations and the idle core both collect.
    for _ in 0..40 {
        hold_on_the_stack(index);
        for _ in 0..100 {
            let _ = Heap::alloc(kind::RAW, 4096);
        }
        sleep(1).await;
    }
    while ENDED[index].load(Ordering::SeqCst) < TASKS {
        sleep(1).await;
    }
    for _ in 0..200 {
        if Heap::stats().major_collections > 0 && FINALIZED.load(Ordering::SeqCst) == 2 {
            break;
        }
        let _ = Heap::alloc(kind::RAW, 5 << 20);
        sleep(5).await;
    }
    let stats = Heap::stats();
    println!("core {} arenas {} majors {}", core.0, stats.arenas, stats.major_collections.min(1));
    0
}

async fn exhausted(_: CoreId) -> i32 {
    let mut kept = Vec::new();
    loop {
        // As the entry points do: without memory outside a request, `memory_error` ends the process.
        kept.push(Heap::root(Heap::try_alloc(kind::RAW, 8 << 20).unwrap_or_else(rt_abi::fail::memory_error)));
    }
}

fn run_case(case: &str) -> i32 {
    use_collector();
    let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
    match case {
        "healthy" => {
            let code = runtime.run(healthy);
            println!("finalized {}", FINALIZED.load(Ordering::SeqCst));
            println!("freed in use {}", FREED_IN_USE.load(Ordering::SeqCst));
            code
        }
        _ => runtime.run(exhausted),
    }
}

/// The exit code and the output of a case.
fn child(case: &str) -> (Option<i32>, String) {
    let program = std::env::current_exe().expect("this program");
    let output = Command::new(program).env(CASE_VAR, case).output().expect("the case runs");
    let text = [output.stdout, output.stderr].concat();
    (output.status.code(), String::from_utf8_lossy(&text).into_owned())
}

pub(crate) fn main() {
    if let Ok(case) = std::env::var(CASE_VAR) {
        std::process::exit(run_case(&case));
    }
    let (code, output) = child("healthy");
    let expected = ["core 0 arenas 0 majors 1", "core 1 arenas 0 majors 1", "finalized 2", "freed in use 0"];
    assert!(code == Some(0) && expected.iter().all(|line| output.contains(line)), "healthy: {code:?}\n{output}");
    let (code, output) = child("exhausted");
    assert!(code == Some(137) && output.contains("ERR_OUT_OF_MEMORY"), "exhausted: {code:?}\n{output}");
}
