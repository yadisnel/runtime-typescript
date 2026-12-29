//! A function whose frame has several pages overflows on the guard page of its stack (005 FR-018), and does not jump over
//! it into the memory below. The program runs itself again: the child calls the function on a stack that has a guard page
//! and, under it, the pages of a file. The function only uses the two ends of its frame before it calls itself, so
//! without the probes of the prologue the calls go on in the file.

use std::ffi::c_void;
use std::fmt::Write as _;
use std::fs::File;
use std::os::fd::AsRawFd as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::process::Command;
use std::ptr::null_mut;

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
const FILE_VARIABLE: &str = "RT_BIG_FRAMES_FILE";
const TEST: &str = "an_overflow_does_not_jump_over_the_guard_page";
/// The numbers that a frame has room for, 40 KiB of them: more than a page of 16 KiB, which macOS has.
const KEPT: usize = 5_000;
/// The largest page of the two systems.
const GUARD: usize = 16 << 10;
const STACK: usize = 1 << 20;
/// The calls: more than the stack has room for. The file has room for all of them, so that without the probes they end
/// well and what they wrote is in it.
const CALLS: i64 = 100;
const BELOW: usize = 8 << 20;

const PROT_NONE: i32 = 0;
const PROT_READ_WRITE: i32 = 3;
const MAP_SHARED: i32 = 1;
const MAP_PRIVATE: i32 = 2;
const MAP_FIXED: i32 = 0x10;
const MAP_ANONYMOUS: i32 = if cfg!(target_os = "macos") { 0x1000 } else { 0x20 };
const SIGBUS: i32 = if cfg!(target_os = "macos") { 10 } else { 7 };
const SIGSEGV: i32 = 11;

/// `pthread_attr_t`, which has at most 64 bytes in the systems of the tests.
#[repr(C)]
struct Attributes([u64; 8]);

unsafe extern "C" {
    fn mmap(at: *mut c_void, len: usize, prot: i32, flags: i32, file: i32, offset: i64) -> *mut c_void;
    fn mprotect(at: *mut c_void, len: usize, prot: i32) -> i32;
    fn pthread_attr_init(attributes: *mut Attributes) -> i32;
    fn pthread_attr_setstack(attributes: *mut Attributes, at: *mut c_void, len: usize) -> i32;
    fn pthread_create(
        thread: *mut *mut c_void,
        attributes: *const Attributes,
        start: extern "C" fn(*mut c_void) -> *mut c_void,
        argument: *mut c_void,
    ) -> i32;
    fn pthread_join(thread: *mut c_void, result: *mut *mut c_void) -> i32;
}

/// `deep` calls itself as many times as it is told, and has a path that keeps [`KEPT`] numbers in its frame.
fn source() -> String {
    let mut text = "module \"m.ts\"\nfile \"m.ts\"\n\n\
        fn @m.ts#next(v0: i64) -> i64 span(m.ts:1:1) {\nblock0:\n    return v0\n}\n\n\
        fn @m.ts#deep(v0: i64) -> i64 span(m.ts:3:1) {\nblock0:\n    v1 = iconst.i64 0\n    v2 = icmp.eq v0, v1\n    \
        branch v2, block1, block2\nblock1:\n"
        .to_owned();
    let first = 3;
    for value in first..first + KEPT {
        let _ = writeln!(text, "    v{value} = call @m.ts#next(v0)");
    }
    let mut sum = first;
    for value in first + 1..first + KEPT {
        let to = value + KEPT;
        let _ = writeln!(text, "    v{to} = iadd.wrapping v{sum}, v{value}");
        sum = to;
    }
    let [less, one, given] = [1, 2, 3].map(|more| sum + more);
    let _ = write!(
        text,
        "    return v{sum}\nblock2:\n    v{one} = iconst.i64 1\n    v{less} = isub.wrapping v0, v{one}\n    \
         v{given} = call @m.ts#deep(v{less})\n    return v{given}\n}}\n"
    );
    text
}

extern "C" fn overflow(function: *mut c_void) -> *mut c_void {
    // SAFETY: the function `deep`, with this type.
    let deep = unsafe { std::mem::transmute::<*mut c_void, extern "C-unwind" fn(i64) -> i64>(function) };
    std::hint::black_box(deep(CALLS));
    null_mut()
}

/// Calls `deep` on a stack with a guard page and the file at `path` under it.
fn run_over(path: &Path) {
    let module = rtc_ir::parser::parse(&source()).unwrap_or_else(|error| panic!("{error:?}"));
    let program = rtc_ir::Program { modules: vec![module], ..rtc_ir::Program::default() };
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Release));
    let objects = objects.unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let program = Program::load(&files);
    let file = File::options().read(true).write(true).open(path).expect("the file");
    let (mut attributes, mut thread) = (Attributes([0; 8]), null_mut());
    // SAFETY: the mapping is of this function, and has the file, the guard and the stack one after another.
    unsafe {
        let all =
            mmap(null_mut(), BELOW + GUARD + STACK, PROT_READ_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0).cast::<u8>();
        assert_ne!(all.addr(), usize::MAX, "the memory");
        let below = mmap(all.cast(), BELOW, PROT_READ_WRITE, MAP_SHARED | MAP_FIXED, file.as_raw_fd(), 0);
        assert_eq!(below.addr(), all.addr(), "the file is under the guard");
        assert_eq!(mprotect(all.add(BELOW).cast(), GUARD, PROT_NONE), 0);
        assert_eq!(pthread_attr_init(&raw mut attributes), 0);
        assert_eq!(pthread_attr_setstack(&raw mut attributes, all.add(BELOW + GUARD).cast(), STACK), 0);
        let function = program.function("m.ts::deep").cast_mut().cast();
        assert_eq!(pthread_create(&raw mut thread, &raw const attributes, overflow, function), 0);
        pthread_join(thread, null_mut());
    }
}

#[test]
fn an_overflow_does_not_jump_over_the_guard_page() {
    if let Some(path) = std::env::var_os(FILE_VARIABLE) {
        run_over(Path::new(&path));
        return;
    }
    let path = std::env::temp_dir().join(format!("rt-big-frames-{}", std::process::id()));
    File::create(&path).and_then(|file| file.set_len(BELOW as u64)).expect("a file");
    let program = std::env::current_exe().expect("this program");
    let output = Command::new(program)
        .args([TEST, "--exact", "--nocapture"])
        .env(FILE_VARIABLE, &path)
        .output()
        .expect("the child");
    let below = std::fs::read(&path).expect("the file");
    std::fs::remove_file(&path).expect("the file goes");
    let errors = String::from_utf8_lossy(&output.stderr);
    let written = below.iter().filter(|byte| **byte != 0).count();
    assert_eq!(written, 0, "the calls went on under the guard page: {}", output.status);
    assert!(matches!(output.status.signal(), Some(SIGSEGV | SIGBUS)), "{}: {errors}", output.status);
}
