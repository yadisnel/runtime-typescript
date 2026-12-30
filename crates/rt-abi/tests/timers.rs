//! The timers of compiled code on the cores (019 FR-015): each one ends when its time has come and not before, in the
//! order of their times, and an executable goes on until the last one ends. One engine per process: the program runs an
//! executable in a child with `RT_TIMERS_CASE` set (`harness = false`).

#[cfg(target_os = "linux")]
rt_runtime::use_engine_allocator!();

#[cfg(target_os = "linux")]
mod cases {
    use std::cell::RefCell;
    use std::process::Command;
    use std::ptr::NonNull;
    use std::time::{Duration, Instant};

    use rt_abi::entry::{rt_await, rt_promise_new};
    use rt_abi::settled::Settled;
    use rt_abi::timers::{rt_timer_clear, rt_timer_new, rt_timer_wait};
    use rt_gc::Heap;
    use rt_runtime::settings::Settings;
    use rt_runtime::start::{Image, Program, run};

    const CASE_VAR: &str = "RT_TIMERS_CASE";
    const VOID_PROMISE: u32 = 310;
    /// One type: its number, its size, its two pointers and no places.
    static TYPES: &[u32] = &[1, VOID_PROMISE, 32, 2, 16, 24, 0];
    const HEAP: u8 = 0;

    struct Set {
        promise: usize,
        name: &'static str,
        delay: Duration,
        at: Instant,
    }

    thread_local! {
        static SET: RefCell<Vec<Set>> = const { RefCell::new(Vec::new()) };
    }

    /// Sets a timer that writes `name` when it ends.
    fn set(name: &'static str, delay: u32) -> i64 {
        let (id, at) = (rt_timer_new(), Instant::now());
        // SAFETY: a promise without a value, which waits for itself; the handle keeps it until the table of timers does.
        unsafe {
            let promise = rt_promise_new(VOID_PROMISE, HEAP);
            let _root = Heap::root(NonNull::new(promise).expect("a promise"));
            rt_await(promise, promise, ended);
            rt_timer_wait(promise, id, delay.into());
            let delay = Duration::from_millis(delay.into());
            SET.with_borrow_mut(|all| all.push(Set { promise: promise.addr(), name, delay, at }));
        }
        id
    }

    extern "C-unwind" fn ended(promise: *mut u8) {
        let (name, is_early) = SET.with_borrow_mut(|all| {
            let at = all.iter().position(|set| set.promise == promise.addr()).expect("a timer of this core");
            let set = all.swap_remove(at);
            (set.name, set.at.elapsed() < set.delay)
        });
        println!("{} {name}{}", rt_runtime::core_id().0, if is_early { " too early" } else { "" });
        if name == "second" {
            set("from a callback", 30);
        }
    }

    fn initialize() -> Option<Settled> {
        set("third", 50);
        set("first", 0);
        let cleared = set("cleared", 10);
        set("second", 20);
        set("second too", 20);
        rt_timer_clear(cleared);
        None
    }

    pub fn main() {
        if std::env::var_os(CASE_VAR).is_some() {
            let image = Image { manifest: &[], types: TYPES, locales: &[], zones: &[] };
            let settings = Settings::default();
            let program = Program { initialize, roots: |_| {}, serve: None, settings, is_check: false };
            std::process::exit(run(image, program));
        }
        let child = Command::new(std::env::current_exe().expect("this program")).env(CASE_VAR, "1").output();
        let output = child.expect("a child");
        let (out, errors) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(output.status.success(), "{}: {errors}", output.status);
        let of_first: Vec<&str> = out.lines().filter_map(|line| line.strip_prefix("0 ")).collect();
        let (before, last) = of_first.split_at(3);
        assert_eq!(before, ["first", "second", "second too"]);
        // Both end about 50 ms after the start.
        let mut last = last.to_vec();
        last.sort_unstable();
        assert_eq!(last, ["from a callback", "third"]);
        assert!(!out.contains("too early"), "{out}");
        println!("timers: ok");
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    cases::main();
}
