//! What happens to the errors that no program catches, on the cores of the runtime (005 T008): a rejection that nothing
//! handles is logged once at the end of its task, and the core goes on (FR-015). One engine per process: the program
//! runs each case in a child with `RT_UNCAUGHT_CASE` set (`harness = false`).

#[cfg(target_os = "linux")]
rt_runtime::use_engine_allocator!();

#[cfg(target_os = "linux")]
mod cases {
    use std::mem::offset_of;
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use rt_abi::error::{ErrorClass, new_error};
    use rt_abi::microtasks;
    use rt_abi::promise::{Promise, new_promise, reject};
    use rt_gc::header::Region;
    use rt_gc::object::kind;
    use rt_gc::{Heap, TypeInfo};
    use rt_runtime::{CoreId, Runtime, spawn, use_collector};

    const CASE_VAR: &str = "RT_UNCAUGHT_CASE";
    /// The type id of a promise without value, its size and its pointers.
    const PROMISE: u32 = kind::FIRST_PROGRAM;
    const SIZE: u32 = 32;
    const POINTERS: [u32; 2] = [16, 24];
    const _: () = assert!(size_of::<Promise>() == SIZE as usize);
    const _: () = assert!(offset_of!(Promise, continuations) == POINTERS[0] as usize);
    const _: () = assert!(offset_of!(Promise, reason) == POINTERS[1] as usize);

    static MICROTASKS: AtomicU32 = AtomicU32::new(0);

    extern "C-unwind" fn microtask(_: *mut u8) {
        MICROTASKS.fetch_add(1, Ordering::SeqCst);
    }

    /// Queues a microtask and rejects a promise that nothing handles.
    fn reject_one(core: CoreId) {
        let promise = new_promise(PROMISE, Region::Heap).expect("memory");
        let kept = Heap::root(promise);
        let error = new_error(ErrorClass::Range, "ERR_TEST", &format!("of core {}", core.0)).expect("memory");
        // SAFETY: a live promise and a live error, and a microtask that takes nothing.
        unsafe {
            reject(promise, error.as_ptr()).expect("both are in the heap");
            microtasks::enqueue(microtask, std::ptr::null_mut());
        }
        drop(kept);
    }

    /// The end of a task runs its microtasks and reports its rejections. The code of `main` is no task of `spawn`.
    async fn rejected(core: CoreId) -> i32 {
        spawn(async move { reject_one(core) });
        let _ = rt_engine::engine::core::sleep::sleep_steady(Duration::from_millis(5)).await;
        i32::from(MICROTASKS.load(Ordering::SeqCst) == 0)
    }

    pub fn main() {
        if std::env::var_os(CASE_VAR).is_some() {
            use_collector();
            TypeInfo::register(PROMISE, SIZE, &POINTERS);
            let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
            std::process::exit(runtime.run(rejected));
        }
        let program = std::env::current_exe().expect("this program");
        let output = Command::new(program).env(CASE_VAR, "rejected").output().expect("the case runs");
        let logged = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{logged}");
        for core in 0..2 {
            let line = format!(
                "error: core {core}: a promise was rejected and nothing handles it: RangeError: of core {core}\n"
            );
            assert_eq!(logged.matches(&line).count(), 1, "{logged}");
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    cases::main();
}
