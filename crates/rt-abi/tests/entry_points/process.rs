//! What a program asks of the process (`contracts/api-process.md`), with a host that the test plays.

use std::cell::{Cell, RefCell};
use std::pin::pin;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Once;
use std::task::{Context, Poll, Waker};
use std::thread;

use rt_abi::array::Array;
use rt_abi::entry::{rt_await, rt_promise_new, rt_string_from_utf8};
use rt_abi::microtasks;
use rt_abi::process_entry::{
    Host, has_read, reloaded, rt_process_arguments, rt_process_folder, rt_process_variables, rt_reload_count,
    rt_reload_wait, rt_settings_read, rt_settings_tell, rt_terminal_columns, rt_terminal_is, rt_terminal_line,
    rt_terminal_wait, rt_terminal_write, set_host,
};
use rt_abi::string_object::bytes;
use rt_abi::terminal;
use rt_abi::timers::Idle;
use rt_gc::{CollectKind, Heap, RootHandle, TypeInfo};

use crate::common::Core;

const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 311;

thread_local! {
    static READS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    static ENDED: Cell<usize> = const { Cell::new(0) };
    static FLUSHES: Cell<usize> = const { Cell::new(0) };
}

fn start_process() -> Core {
    static HOST: Once = Once::new();
    HOST.call_once(|| {
        set_host(Host {
            arguments: || vec!["--port".to_owned(), "ñ".to_owned()],
            exit: |code| std::process::exit(code),
            flush: || FLUSHES.set(FLUSHES.get() + 1),
            settings: |path, reloads| format!("!{path} {reloads}"),
            is_terminal: terminal::is_terminal,
            columns: terminal::columns,
            read: |is_hidden| READS.with_borrow_mut(|reads| reads.push(is_hidden)),
        });
    });
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

/// An entry point that makes something in a region.
type Maker = unsafe extern "C-unwind" fn(u8) -> *mut u8;

fn text(make: Maker) -> String {
    // SAFETY: the core is started, and nothing collects before the string is read.
    text_of(unsafe { make(HEAP) })
}

fn text_of(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(NonNull::new(string).expect("a string")) }.to_vec()).expect("a text")
}

fn texts(make: Maker) -> Vec<String> {
    // SAFETY: the core is started, and nothing collects before the array of strings is read.
    let array: &Array = unsafe { NonNull::new(make(HEAP)).expect("an array").cast().as_ref() };
    let first = array.elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
    let count = usize::try_from(array.length).expect("a length");
    // SAFETY: an index under the length.
    (0..count).map(|at| text_of(unsafe { first.add(at).read() })).collect()
}

extern "C-unwind" fn ended(_: *mut u8) {
    ENDED.set(ENDED.get() + 1);
}

/// Gives `wait` a promise that nothing but the process keeps, whose end is counted.
fn wait(wait: impl FnOnce(*mut u8)) {
    // SAFETY: a promise without a value, which waits for itself; nothing collects before the process has it.
    unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        let _root: RootHandle = Heap::root(NonNull::new(promise).expect("a promise"));
        rt_await(promise, promise, ended);
        wait(promise);
    }
}

fn ask(is_hidden: bool) {
    // SAFETY: `wait` gives a pending promise without a value.
    wait(|promise| unsafe { rt_terminal_wait(promise, is_hidden.into()) });
}

fn watch(seen: i64) {
    // SAFETY: as above.
    wait(|promise| unsafe { rt_reload_wait(promise, seen) });
}

fn run_microtasks() {
    microtasks::run();
}

fn take_ended() -> usize {
    run_microtasks();
    ENDED.replace(0)
}

#[test]
fn the_process_gives_its_arguments_and_its_variables() {
    let _core = start_process();
    assert_eq!(texts(rt_process_arguments), ["--port", "ñ"]);
    let variables = texts(rt_process_variables);
    assert_eq!(variables.len() % 2, 0);
    let path = std::env::var("PATH").expect("a path");
    assert!(variables.chunks(2).any(|pair| pair == ["PATH", path.as_str()]), "{variables:?}");
    let program = std::env::current_exe().expect("a program");
    assert_eq!(text(rt_process_folder), program.parent().expect("a folder").to_string_lossy());
}

#[test]
fn a_text_for_the_terminal_goes_after_what_waits_in_the_log() {
    let _core = start_process();
    // SAFETY: a live string.
    unsafe { rt_terminal_write(2, string("")) };
    assert_eq!(FLUSHES.replace(0), 1);
}

#[test]
fn the_host_reads_the_settings() {
    let _core = start_process();
    // SAFETY: a live string.
    assert_eq!(text_of(unsafe { rt_settings_read(string("a.toml"), 3, HEAP) }), "!a.toml 3");
}

/// The variable that makes a process of this test the one whose cores tell of their settings.
const TELLS_VARIABLE: &str = "RT_TEST_TELLS";

fn tell(text: &str, reloads: i64, code: i32) {
    // SAFETY: a live string.
    unsafe { rt_settings_tell(string(text), reloads, code) };
}

/// Tells of the settings of three loads, the last one wrong, on several cores.
fn tell_on_every_core() -> ! {
    let _core = start_process();
    for (text, reloads) in [("first\n", 0), ("the same\n", 0), ("second\n", 1), ("late\n", 0)] {
        tell(text, reloads, 0);
    }
    let cores = [0; 4].map(|_| {
        thread::spawn(|| {
            let _core = start_process();
            tell("wrong\n", 2, 78);
        })
    });
    for core in cores {
        // The process ends before any of them does.
        let _ = core.join();
    }
    panic!("the process goes on")
}

#[test]
fn one_core_tells_of_the_settings_and_wrong_ones_end_the_process() {
    if std::env::var_os(TELLS_VARIABLE).is_some() {
        tell_on_every_core();
    }
    let name = "process::one_core_tells_of_the_settings_and_wrong_ones_end_the_process";
    let program = std::env::current_exe().expect("a program");
    let mut command = Command::new(program);
    let output = command.args([name, "--exact", "--nocapture"]).env(TELLS_VARIABLE, "1").output();
    let output = output.expect("the process runs");
    let told = String::from_utf8_lossy(&output.stderr);
    assert_eq!((output.status.code(), told.as_ref()), (Some(78), "first\nsecond\nwrong\n"));
}

#[test]
fn a_stream_that_does_not_exist_is_no_terminal() {
    let _core = start_process();
    for stream in [-1, 3, i64::MAX] {
        assert_eq!((rt_terminal_is(stream), rt_terminal_columns(stream)), (0, 0));
    }
}

#[test]
fn prompts_are_read_one_after_the_other() {
    let _core = start_process();
    let mut context = Context::from_waker(Waker::noop());
    let mut idle = pin!(Idle);
    ask(false);
    ask(true);
    assert_eq!(READS.take(), [false], "the second one waits for the first");
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Pending);
    Heap::collect(CollectKind::Major);
    has_read("one\n".to_owned(), run_microtasks);
    assert_eq!((take_ended(), READS.take()), (1, vec![true]));
    assert_eq!(text(rt_terminal_line), "one\n");
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Pending);
    has_read(String::new(), run_microtasks);
    assert_eq!((take_ended(), READS.take()), (1, vec![]));
    assert_eq!(text(rt_terminal_line), "");
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()));
}

#[test]
fn a_prompt_that_an_answer_brings_is_read_once() {
    let _core = start_process();
    ask(false);
    assert_eq!(READS.take(), [false]);
    // The program goes on with the answer and asks for a password.
    has_read("one\n".to_owned(), || ask(true));
    assert_eq!(READS.take(), [true]);
    has_read("two\n".to_owned(), || ask(false));
    assert_eq!(READS.take(), [false]);
    has_read("three\n".to_owned(), run_microtasks);
    assert_eq!((take_ended(), READS.take()), (3, vec![]));
}

#[test]
fn a_reload_ends_the_waits_and_one_that_was_missed_does_too() {
    let _core = start_process();
    assert_eq!(rt_reload_count(), 0);
    watch(0);
    watch(0);
    assert_eq!(take_ended(), 0);
    Heap::collect(CollectKind::Major);
    reloaded(run_microtasks);
    assert_eq!((take_ended(), rt_reload_count()), (2, 1));
    watch(0);
    assert_eq!(take_ended(), 1, "the program knew of none");
    watch(1);
    assert_eq!(take_ended(), 0);
}
