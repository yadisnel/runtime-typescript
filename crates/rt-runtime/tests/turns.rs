//! The turns of compiled code on the engine (009 FR-012, SC-003, D-080): short requests are served while a long loop
//! runs; no other code of the request of that loop runs before it ends; a core parks 32 turns and no more; the
//! collector reads the stacks that are parked; microtasks run before the next task of the reactor (005 FR-014). One
//! engine per process: the program runs each case in a child with `RT_TURNS_CASE` set (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rt_abi::entry::rt_preempt_yield;
use rt_abi::microtasks::enqueue_function;
use rt_abi::turns::MAX_PARKED;
use rt_engine::engine::core::preempt::rt_need_preempt;
use rt_engine::engine::core::sleep::sleep_steady;
use rt_gc::object::kind;
use rt_gc::{Arena, CollectKind, Heap, TaskKind};
use rt_runtime::{Owner, Runtime, spawn, turn, use_collector};

const CASE_VAR: &str = "RT_TURNS_CASE";
const CASES: [&str; 5] = ["loop", "order", "limit", "collector", "microtasks"];
/// The turns of the loop of SC-003.
const LONG: u64 = 1_000_000_000;
/// The longest a short request may take at p99 (SC-003).
const SHORT_P99: Duration = Duration::from_millis(2);
const TURNS: usize = MAX_PARKED + 8;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn log(text: &'static str) {
    LOG.with_borrow_mut(|log| log.push(text));
}

extern "C-unwind" fn microtask(_: *mut u8) {
    log("microtask");
}

/// A loop as compiled code has it, with its preemption point.
fn count(turns: u64) -> u64 {
    let mut sum = 0_u64;
    for i in 0..turns {
        if rt_need_preempt() {
            rt_preempt_yield();
        }
        sum = std::hint::black_box(sum.wrapping_add(i));
    }
    sum
}

/// Loops as [`count`] until `is_over`.
fn wait_until(is_over: impl Fn() -> bool) {
    while !is_over() {
        count(1000);
    }
}

async fn pause() {
    let _ = sleep_steady(Duration::from_millis(1)).await;
}

/// Runs `f` as a request, in a task with its own arena.
fn request(owner: Owner, f: impl FnOnce() + 'static) {
    spawn(Arena::run(TaskKind::Request, async move { turn(owner, f).await.expect("memory for a stack") }));
}

/// The p99 of short requests while a request runs the long loop.
async fn long_loop() {
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    request(Owner::request(), move || {
        std::hint::black_box(count(LONG));
        over.set(true);
    });
    let mut times = Vec::new();
    while !is_over.get() {
        let start = Instant::now();
        turn(Owner::request(), || count(10)).await.expect("memory for a stack");
        times.push(start.elapsed());
        pause().await;
    }
    times.sort_unstable();
    assert!(times.len() > 100, "{} short requests during the loop", times.len());
    let (p50, p99) = (times[times.len() / 2], times[times.len() * 99 / 100]);
    println!("{} short requests: p50 {p50:?}, p99 {p99:?}, longest {:?}", times.len(), times[times.len() - 1]);
    assert!(p99 < SHORT_P99, "p99 {p99:?}");
}

/// The code of a request that yields runs whole before its microtasks and before its next turn.
async fn order() {
    let (own, others) = (Owner::request(), Rc::new(Cell::new(0)));
    let seen = Rc::clone(&others);
    request(own, move || {
        enqueue_function(microtask);
        log("start");
        wait_until(|| seen.get() >= 3);
        log("end");
    });
    assert!(own.is_parked(), "the loop waits for others");
    let next = Rc::new(Cell::new(false));
    let is_done = Rc::clone(&next);
    request(own, move || {
        log("next");
        is_done.set(true);
    });
    for _ in 0..3 {
        let others = Rc::clone(&others);
        request(Owner::request(), move || others.set(others.get() + 1));
        pause().await;
    }
    while !next.get() {
        pause().await;
    }
    assert_eq!(LOG.take(), ["start", "end", "microtask", "next"]);
}

/// More turns than a core parks: those over the limit go on without yielding, and all end.
async fn limit() {
    let (ended, most) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let owners: Rc<[Owner]> = (0..TURNS).map(|_| Owner::request()).collect();
    for &owner in &*owners {
        let (ended, most, owners) = (Rc::clone(&ended), Rc::clone(&most), Rc::clone(&owners));
        request(owner, move || {
            let start = Instant::now();
            wait_until(|| {
                most.set(most.get().max(owners.iter().filter(|owner| owner.is_parked()).count()));
                start.elapsed() > Duration::from_millis(20)
            });
            ended.set(ended.get() + 1);
        });
    }
    while ended.get() < TURNS {
        pause().await;
    }
    assert_eq!(most.get(), MAX_PARKED);
}

/// An object that only a parked stack has stays through a collection of another request, and goes after its turn.
async fn collector() {
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    let owner = Owner::request();
    request(owner, move || {
        let object = std::hint::black_box(Heap::alloc(kind::RAW, 64));
        Heap::register_finalizer(object, |_| log("finalized"));
        wait_until(|| over.get());
        std::hint::black_box(object);
    });
    assert!(owner.is_parked());
    collect().await;
    assert_eq!(LOG.take(), Vec::<&str>::new(), "the parked stack has the object");
    is_over.set(true);
    owner.free().await;
    while LOG.with_borrow(Vec::is_empty) {
        collect().await;
    }
}

/// Collects in a turn, and lets the finalizers run.
async fn collect() {
    turn(Owner::request(), || Heap::collect(CollectKind::Major)).await.expect("memory for a stack");
    spawn(async {});
    pause().await;
}

/// The microtasks that a task queued run before the task that was ready after it.
async fn microtasks() {
    for name in ["first", "second"] {
        spawn(async move {
            pause().await;
            log(name);
            enqueue_function(microtask);
        });
    }
    while LOG.with_borrow(Vec::len) < 4 {
        pause().await;
    }
    let log = LOG.take();
    assert!(log == ["first", "microtask", "second", "microtask"], "{log:?}");
}

fn run_case(case: &str) -> i32 {
    let case = CASES.into_iter().find(|name| *name == case).expect("a case");
    use_collector();
    let runtime = Runtime::builder().cores(1).memory_per_core(512 << 20).build().expect("build");
    runtime.run(move |_| async move {
        match case {
            "loop" => long_loop().await,
            "order" => order().await,
            "limit" => limit().await,
            "collector" => collector().await,
            _ => microtasks().await,
        }
        0
    })
}

pub(crate) fn main() {
    if let Ok(case) = std::env::var(CASE_VAR) {
        std::process::exit(run_case(&case));
    }
    for case in CASES {
        let program = std::env::current_exe().expect("this program");
        let output = Command::new(program).env(CASE_VAR, case).output().expect("the case runs");
        let text = String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned();
        assert!(output.status.success(), "{case}: {}\n{text}", output.status);
        print!("{case}: {text}");
    }
}
