//! What the runtime says of the calls of a program when a core panics, holds a task too long (017 T007) or
//! overflows its stack in native code (005 T016). A function of
//! this file plays the compiled one, with a table of lines that describes it. One engine per process: the program runs
//! each case in a child with `RT_FRAMES_CASE` set (`harness = false`).

#[cfg(target_os = "linux")]
rt_runtime::use_engine_allocator!();

#[cfg(target_os = "linux")]
mod cases {
    use std::hint::black_box;
    use std::process::Command;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::time::{Duration, Instant};

    use rt_runtime::{CoreId, Owner, Runtime, turn, use_collector};

    const CASE_VAR: &str = "RT_FRAMES_CASE";
    /// The bytes after the start of a function that count as its own.
    const SIZE: u32 = 4096;
    /// Longer than the 50 ms of the stall detector.
    const STALL: Duration = Duration::from_millis(400);

    /// The table of lines, near the code as in an executable of rt.
    static TABLE: [AtomicU8; 64] = [const { AtomicU8::new(0) }; 64];

    /// A table with `function` at 21:8 of `src/app.ts`, with the name `GET`.
    fn describe(function: *const ()) {
        let start = function.addr().wrapping_sub(TABLE.as_ptr().addr()).cast_signed();
        let start = i32::try_from(start).expect("the table is near the code").cast_unsigned();
        let size = u32::try_from(TABLE.len()).expect("a small table");
        let words = [size, 1, 1, start, SIZE, 51, 36];
        let words: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let bytes = [b"RTLN\x02\0\0\0", &words[..], b"\x0asrc/app.ts\x03GET", &[0, 47, 0, 1, 0, 21, 8]].concat();
        for (to, from) in TABLE.iter().zip(bytes) {
            to.store(from, Ordering::Relaxed);
        }
        // SAFETY: a whole table, which nobody writes again.
        unsafe { rt_abi::symbolize::set_table(TABLE.as_ptr().cast()) };
    }

    #[inline(never)]
    fn panics() -> i32 {
        assert!(black_box(false), "planned");
        0
    }

    #[inline(never)]
    fn stalls() -> i32 {
        let start = Instant::now();
        while start.elapsed() < STALL {
            black_box(0);
        }
        0
    }

    /// Uses the stack until its end, as native code that recurses does.
    #[inline(never)]
    fn overflows() -> i32 {
        fn deeper(depth: i32) -> i32 {
            if black_box(depth) == i32::MAX {
                return 0;
            }
            let block = black_box([depth; 256]);
            deeper(depth + 1) + block[0]
        }
        black_box(deeper(0))
    }

    /// As compiled code runs, on the stack of a turn.
    fn run_in_turn(function: fn() -> i32) -> i32 {
        describe(function as *const ());
        use_collector();
        let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build");
        runtime.run(move |_: CoreId| async move { turn(Owner::CORE, function).await.expect("a stack") })
    }

    fn run(function: fn() -> i32) -> i32 {
        describe(function as *const ());
        use_collector();
        let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build");
        runtime.run(move |_: CoreId| async move { function() })
    }

    pub fn main() {
        match std::env::var(CASE_VAR).as_deref() {
            Ok("panics") => std::process::exit(run(panics)),
            Ok("stalls") => std::process::exit(run(stalls)),
            Ok("overflows") => std::process::exit(run(overflows)),
            Ok("overflows in a turn") => std::process::exit(run_in_turn(overflows)),
            _ => {}
        }
        let program = std::env::current_exe().expect("this program");
        for (case, code, expected) in [
            ("panics", Some(101), "calls of the program:\n    at GET (src/app.ts:21:8)\n"),
            ("stalls", Some(0), " (GET src/app.ts:21:8)"),
            // A signal ends it, so it has no code.
            ("overflows", None, "rt: core 0: the stack overflowed (GET src/app.ts:21:8)\n"),
            ("overflows in a turn", None, "rt: core 0: the stack overflowed (GET src/app.ts:21:8)\n"),
        ] {
            let output = Command::new(&program).env(CASE_VAR, case).output().expect("the case runs");
            let written =
                [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
            assert_eq!(output.status.code(), code, "{case}: {written}");
            assert!(written.contains(expected), "{case}: {written}");
            println!("test {case} ... ok");
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    cases::main();
}
