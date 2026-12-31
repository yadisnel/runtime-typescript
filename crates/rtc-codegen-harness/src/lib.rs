//! Runs the objects of a back end in the process of a test or of the worker of `comptime`: it copies their sections to executable memory,
//! applies their relocations, tells the unwinder about their frames and gives them the runtime functions of `rt-abi`.
//!
//! A process runs one program, because the types of the collector are of the whole process.

pub mod confine;
pub mod counting;
pub mod elf;
mod image;
pub mod memory;
mod relocate;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_abi::header::Region;
use rt_abi::parcel::Parcel;
use rt_abi::promise::{Promise, PromiseState};
use rt_abi::smp_entry;
use rt_abi::timers::{self, Host};
use rt_abi::{calls, jobs, microtasks, start_core, string_object, symbolize, weak_entry};
use rt_gc::roots::{ProgramRoots, Roots};
use rt_gc::type_info::TypeInfo;
use rt_gc::{Arena, CollectKind, GcParams, Heap, RootHandle};

use crate::image::Image;

/// The memory of the heap of a program.
const HEAP: usize = 256 << 20;
/// How much the heap grows before a collection: little, so that every test collects.
const THRESHOLD: usize = 64 << 10;

unsafe extern "C" {
    fn __register_frame(frame: *const u8);
}

thread_local! {
    /// `rt_program_roots` of the program of this thread.
    static ROOTS: Cell<Option<ProgramRoots>> = const { Cell::new(None) };
}

/// A loaded program, on a core with a heap that checks itself at every collection.
#[derive(Debug)]
pub struct Program {
    image: Image,
}

extern "C" fn need_preempt() -> bool {
    true
}

/// Two integers that differ, as `need_preempt` says.
#[repr(align(8))]
struct Monitor([u32; 2]);

extern "C" fn preempt_monitor() -> *const u32 {
    static ASKED: Monitor = Monitor([1, 0]);
    ASKED.0.as_ptr()
}

extern "C" fn fs_module() -> i64 {
    rt_std_fs::calls::MODULE.address()
}

/// Whether `module` is that of `rt:fs`.
#[must_use]
pub fn is_of_files(module: &'static calls::Module) -> bool {
    std::ptr::eq(module, &raw const rt_std_fs::calls::MODULE)
}

extern "C" fn sql_module() -> i64 {
    rt_std_sql::calls::MODULE.address()
}

extern "C" fn storage_module() -> i64 {
    rt_std_storage::calls::MODULE.address()
}

extern "C" fn http_client_module() -> i64 {
    rt_std_http::client::calls::MODULE.address()
}

extern "C" fn mail_module() -> i64 {
    rt_std_mail::calls::MODULE.address()
}

extern "C" fn nats_module() -> i64 {
    rt_std_nats::calls::MODULE.address()
}

extern "C" fn social_module() -> i64 {
    rt_std_og::calls::MODULE.address()
}

extern "C" fn telemetry_module() -> i64 {
    rt_std_telemetry::calls::MODULE.address()
}

extern "C" fn net_module() -> i64 {
    rt_std_net::calls::MODULE.address()
}

extern "C" fn request_module() -> i64 {
    rt_std_http::request::MODULE.address()
}

extern "C" fn redis_module() -> i64 {
    rt_std_redis::calls::MODULE.address()
}

/// The symbols the program gets from outside: those of `rt-abi`, those the engine defines and the native modules.
fn external(name: &str) -> Option<u64> {
    let engine = [
        ("rt_need_preempt", need_preempt as *const ()),
        ("rt_preempt_monitor", preempt_monitor as *const ()),
        ("__tls_get_addr", need_preempt as *const ()),
        ("rt_fs_module", fs_module as *const ()),
        ("rt_sql_module", sql_module as *const ()),
        ("rt_storage_module", storage_module as *const ()),
        ("rt_http_client_module", http_client_module as *const ()),
        ("rt_mail_module", mail_module as *const ()),
        ("rt_nats_module", nats_module as *const ()),
        ("rt_social_module", social_module as *const ()),
        ("rt_telemetry_module", telemetry_module as *const ()),
        ("rt_net_module", net_module as *const ()),
        ("rt_redis_module", redis_module as *const ()),
        ("rt_request_module", request_module as *const ()),
    ];
    let mut all = rt_abi::entry::entry_points().into_iter().chain(engine);
    all.find(|(known, _)| *known == name).map(|(_, function)| function.expose_provenance() as u64)
}

fn program_roots(roots: &mut Roots<'_>) {
    if let Some(program) = ROOTS.get() {
        // SAFETY: the function of the loaded program, whose bindings are of this thread.
        unsafe { roots.program(program) };
    }
}

/// Tells the unwinder about the functions of a section. The unwinder of a Mac and the one of musl take one function at
/// a time, and the one of GCC the whole section.
fn register(start: u64, size: usize) {
    let section = std::ptr::with_exposed_provenance::<u8>(usize::try_from(start).expect("an address"));
    // SAFETY: the image has the section, with the zero that ends it, and keeps it for the rest of the process.
    unsafe {
        if cfg!(all(target_os = "linux", target_env = "gnu")) {
            return __register_frame(section);
        }
        let mut at = 0;
        while at + 4 < size {
            let entry = section.add(at);
            let [length, common] = entry.cast::<[[u8; 4]; 2]>().read().map(u32::from_le_bytes);
            let length = length as usize;
            if length == 0 {
                break;
            }
            if common != 0 {
                __register_frame(entry);
            }
            at += length + 4;
        }
    }
}

/// Runs `body`, which calls functions of the program, with the frames below this one as the stack of the core.
fn on_this_stack<R>(body: impl FnOnce() -> R) -> R {
    let base = 0_u128;
    // SAFETY: the frames of the program are below this one, which waits for them.
    let before = unsafe { Heap::set_stack((&raw const base).wrapping_add(1).cast()) };
    let result = body();
    // SAFETY: the stack that was in use.
    unsafe { Heap::set_stack(before) };
    result
}

impl Program {
    /// Loads the objects of a program in this process, whose thread becomes its core. Its collector checks the heap, and
    /// collects at each allocation when `RT_GC_STRESS` is `1`.
    ///
    /// # Panics
    ///
    /// When the objects do not make a program for this machine, or the process has one.
    #[must_use]
    pub fn load(objects: &[&[u8]]) -> Self {
        let asked = GcParams::from_env(|name| std::env::var(name).ok());
        let params = GcParams { verify: true, min_threshold: THRESHOLD, ..asked };
        Self::load_with(objects, HEAP, params)
    }

    /// The same with a heap of `heap` bytes that collects as `params` says.
    ///
    /// # Panics
    ///
    /// As [`Program::load`].
    #[must_use]
    pub fn load_with(objects: &[&[u8]], heap: usize, params: GcParams) -> Self {
        let image = Image::load(objects, &external);
        for (start, size) in &image.frames {
            register(*start, *size);
        }
        let program = Self { image };
        Heap::init_core_with(0, heap, params);
        start_core();
        let types = std::ptr::with_exposed_provenance::<u32>(program.address("rt_program_types"));
        // SAFETY: the table of the program object, which says how many words it has, and which stays.
        TypeInfo::register_table(unsafe { std::slice::from_raw_parts(types, table_words(types)) });
        // SAFETY: the table of the object `@lines`, which stays.
        unsafe { symbolize::set_table(std::ptr::with_exposed_provenance(program.address("rt_program_lines"))) };
        let roots = std::ptr::with_exposed_provenance::<()>(program.address("rt_program_roots"));
        // SAFETY: the function of the program object, with the signature of its contract.
        ROOTS.set(Some(unsafe { std::mem::transmute::<*const (), ProgramRoots>(roots) }));
        Heap::add_root_source(program_roots);
        program
    }

    fn address(&self, name: &str) -> usize {
        let address = self.image.symbols.get(name).unwrap_or_else(|| panic!("the program has no {name}"));
        usize::try_from(*address).expect("an address")
    }

    /// The address of the function `name`, to call it inside [`Program::run`].
    ///
    /// # Panics
    ///
    /// When there is no such function.
    #[must_use]
    pub fn function(&self, name: &str) -> *const () {
        std::ptr::with_exposed_provenance(self.address(name))
    }

    /// Runs `body`, which calls functions of the program, in an arena of its own, as a request has. The objects the
    /// functions give stay where they are until `body` ends or calls another function that allocates.
    pub fn run<R>(&self, body: impl FnOnce() -> R) -> R {
        let _arena = Arena::enter();
        on_this_stack(body)
    }

    /// Calls `name`, a function that takes and gives nothing, inside [`Program::run`].
    ///
    /// # Panics
    ///
    /// When there is no such function.
    pub fn effect(&self, name: &str) {
        // SAFETY: the caller names a function of this type.
        let function = unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn()>(self.function(name)) };
        function();
    }

    /// Collects the whole heap, whose check fails when an object of it points to an arena that has ended. Called outside
    /// [`Program::run`].
    pub fn collect(&self) {
        on_this_stack(collect);
    }

    /// Calls `name`, a function that takes nothing and gives a promise, inside [`Program::run`], and does not wait.
    ///
    /// # Panics
    ///
    /// When there is no such function.
    pub fn begin(&self, name: &str) {
        // SAFETY: the caller names a function of this type.
        let function =
            unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function(name)) };
        function();
    }

    /// Calls `name`, a function that takes nothing, throws nothing and gives a string.
    ///
    /// # Panics
    ///
    /// When there is no such function or its result is not a string.
    #[must_use]
    pub fn call(&self, name: &str) -> String {
        // SAFETY: the caller names a function of this type.
        let function =
            unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function(name)) };
        self.run(|| {
            let result = NonNull::new(function()).expect("a string");
            // SAFETY: the string the function gave; nothing has collected since.
            String::from_utf8(unsafe { string_object::bytes(result) }.to_vec()).expect("a text")
        })
    }

    /// Calls `name`, a function that initializes modules and gives a string, outside any arena as the runtime does.
    ///
    /// # Panics
    ///
    /// When there is no such function or its result is not a string.
    #[must_use]
    pub fn initialize(&self, name: &str) -> String {
        // SAFETY: the caller names a function of this type.
        let function =
            unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function(name)) };
        on_this_stack(|| {
            let result = NonNull::new(function()).expect("a string");
            // SAFETY: the string the function gave; nothing has collected since.
            String::from_utf8(unsafe { string_object::bytes(result) }.to_vec()).expect("a text")
        })
    }

    /// Calls `name`, a function that takes two strings, throws nothing and gives a string.
    ///
    /// # Panics
    ///
    /// When there is no such function or its result is not a string.
    #[must_use]
    pub fn call_with(&self, name: &str, texts: [&str; 2]) -> String {
        // SAFETY: the caller names a function of this type.
        let function = unsafe {
            std::mem::transmute::<*const (), extern "C-unwind" fn(*mut u8, *mut u8) -> *mut u8>(self.function(name))
        };
        self.run(|| {
            let [one, other] = texts.map(|text| {
                string_object::from_utf8(text.as_bytes(), Region::Arena).expect("room for the text").as_ptr()
            });
            let result = NonNull::new(function(one, other)).expect("a string");
            // SAFETY: the string the function gave; nothing has collected since.
            String::from_utf8(unsafe { string_object::bytes(result) }.to_vec()).expect("a text")
        })
    }

    /// Initializes modules that wait, outside any arena as the runtime does. The time goes on to that of their timers.
    ///
    /// # Panics
    ///
    /// When nothing that the program waits for settles the promise of the initialization, or it is rejected.
    pub fn start(&self) {
        // SAFETY: the function of the program object, with the signature of its contract.
        let function = unsafe {
            std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function("rt_program_init"))
        };
        let promise = NonNull::new(function()).expect("modules that wait give a promise");
        let kept = Heap::root(promise);
        microtasks::run();
        while is_pending(kept.object()) && (run_cores() || run_jobs() || run_calls() || run_timers()) {
            collect();
        }
        // SAFETY: the handle keeps the promise.
        let state = unsafe { kept.object().cast::<Promise>().as_ref() }.state;
        assert_eq!(state, PromiseState::Fulfilled, "the initialization of the modules");
    }

    /// Calls `name`, a function that takes nothing and gives a promise, runs the microtasks until there are none and
    /// gives the string that `settled` makes of the promise.
    ///
    /// # Panics
    ///
    /// When there are no such functions or the result is not a string.
    #[must_use]
    pub fn call_async(&self, name: &str, settled: &str) -> String {
        // SAFETY: the caller names functions of these types.
        let (function, settled) = unsafe {
            (
                std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function(name)),
                std::mem::transmute::<*const (), extern "C-unwind" fn(*mut u8) -> *mut u8>(self.function(settled)),
            )
        };
        self.run(|| {
            let promise = Heap::root(NonNull::new(function()).expect("a promise"));
            wait_for(&promise);
            assert!(!is_pending(promise.object()), "`{name}` waits for what never comes");
            let result = NonNull::new(settled(promise.object().as_ptr())).expect("a string");
            // SAFETY: the string the function gave; nothing has collected since.
            String::from_utf8(unsafe { string_object::bytes(result) }.to_vec()).expect("a text")
        })
    }

    /// Runs what the program has left to do until the promise at `address` is settled, or nothing is left; whether it is.
    /// Called inside [`Program::run`], before anything else allocates.
    ///
    /// # Panics
    ///
    /// When `address` is null.
    pub fn settle(&self, address: u64) -> bool {
        let address = usize::try_from(address).expect("an address");
        let object = NonNull::new(std::ptr::with_exposed_provenance_mut(address)).expect("a promise");
        let promise = Heap::root(object);
        wait_for(&promise);
        !is_pending(promise.object())
    }
}

/// Runs what the program has left to do until `promise` is settled, or nothing is left.
fn wait_for(promise: &RootHandle) {
    microtasks::run();
    // The clock stops when the program has its result: a job of `schedule` always has another time to wait for.
    let goes_on = || run_cores() || run_jobs() || run_calls() || (is_pending(promise.object()) && run_timers());
    while goes_on() {}
    while is_pending(promise.object()) && WORLD.get().is_some_and(|happen| happen()) {
        while goes_on() {}
    }
    // What an idle core does: it collects, and the functions that wait for the death of an object run.
    while is_pending(promise.object()) {
        if !collect() {
            break;
        }
        while goes_on() {}
    }
}

thread_local! {
    /// The time that the timers see, which goes on when nothing else is left to do, and when they asked to be called.
    static TIME: Cell<(i64, Option<i64>)> = const { Cell::new((0, None)) };
}

/// What gives the program what it waits for once it has nothing else to do.
static WORLD: OnceLock<fn() -> bool> = OnceLock::new();

/// Sets the function that gives a program that waits what comes from outside of it, as a line of the standard input, and
/// says whether there was anything. Called once in a process.
///
/// # Panics
///
/// The second time.
pub fn set_world(happen: fn() -> bool) {
    assert!(WORLD.set(happen).is_ok(), "the world is set twice");
}

/// The nanoseconds of the time that the timers see.
#[must_use]
pub fn timer_time() -> i64 {
    TIME.get().0
}

/// Gives the program timers whose clock goes to the time of the next one at once. Called once in a process.
///
/// # Panics
///
/// The second time.
pub fn use_timers() {
    timers::set_host(Host { now: || TIME.get().0, wake_at: |time| TIME.set((TIME.get().0, Some(time))) });
}

thread_local! {
    /// What the program sent to a core.
    static SENT: RefCell<VecDeque<Parcel>> = const { RefCell::new(VecDeque::new()) };
}

/// Makes the program see two cores, 0 and 1. It runs on the core 0, which also gets what it sends to the other one. Called
/// once in a process.
///
/// # Panics
///
/// The second time.
pub fn use_cores() {
    let send = |_, parcel| SENT.with_borrow_mut(|sent| sent.push_back(parcel));
    smp_entry::set_host(smp_entry::Host { id: || 0, count: || 2, send });
}

/// Gives the program the first thing that it sent; whether there was one.
fn run_cores() -> bool {
    let Some(parcel) = SENT.with_borrow_mut(VecDeque::pop_front) else { return false };
    smp_entry::receive(parcel, || {
        microtasks::run();
    });
    true
}

thread_local! {
    /// The slow work that the program asked for and that has not run.
    static WORK: RefCell<VecDeque<(i64, jobs::Work)>> = const { RefCell::new(VecDeque::new()) };
}

/// Runs the slow work of the program, which waits until nothing else is left to do. Called once in a process.
///
/// # Panics
///
/// The second time.
pub fn use_jobs() {
    jobs::set_host(jobs::Host { start: |id, work| WORK.with_borrow_mut(|all| all.push_back((id, work))) });
}

/// Runs the first of the slow work and settles its promise; whether there was one.
fn run_jobs() -> bool {
    let Some((id, work)) = WORK.with_borrow_mut(VecDeque::pop_front) else { return false };
    let outcome =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).map_err(|_| "the work panicked".to_owned());
    jobs::end(id, outcome, || {
        microtasks::run();
    });
    true
}

/// Goes on with the operations that wait for another side; whether one has ended.
fn run_calls() -> bool {
    let has_ended = calls::go_on();
    if has_ended {
        microtasks::run();
    }
    has_ended
}

/// Collects the whole heap, and runs the functions that wait for the death of an object; whether there was one.
fn collect() -> bool {
    Heap::end_job();
    Heap::collect(CollectKind::Major);
    let has_told = weak_entry::notify() != 0;
    microtasks::run();
    has_told
}

/// Goes to the time of the next timer and runs those of that time; whether there was one.
fn run_timers() -> bool {
    let (_, Some(next)) = TIME.get() else { return false };
    TIME.set((next, None));
    timers::run_due(|| {
        microtasks::run();
    });
    true
}

/// Whether nothing has settled `promise`, a live promise of a program.
fn is_pending(promise: NonNull<u8>) -> bool {
    // SAFETY: a promise starts with these fields, whatever its value is.
    unsafe { promise.cast::<Promise>().as_ref() }.state == PromiseState::Pending
}

/// The words of a table of types.
///
/// # Safety
///
/// `table` is a whole table.
unsafe fn table_words(table: *const u32) -> usize {
    let mut words = 1;
    // SAFETY: the caller's contract; each type says how many offsets follow it and how many words after them.
    unsafe {
        for _ in 0..*table {
            words += 3 + *table.add(words + 2) as usize;
            words += 1 + *table.add(words) as usize;
        }
    }
    words
}
