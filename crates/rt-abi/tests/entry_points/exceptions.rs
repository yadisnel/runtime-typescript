//! Exceptions and failures: the entry points that throw, through frames as compiled code has them.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::{caught, finally};
use rt_abi::backtrace::stack;
use rt_abi::dynamic::{Unknown, UnknownField};
use rt_abi::entry::{
    rt_cast_fail, rt_checked_cast_fail, rt_div_zero_fail, rt_error_capture, rt_error_suppress, rt_group_fail,
    rt_index_gap_fail, rt_null_assertion_fail, rt_overflow_fail, rt_property_type_fail, rt_string_from_utf8,
    rt_tdz_fail, rt_throw,
};
use rt_abi::error::{ErrorClass, ErrorObject, new_error, out_of_memory};
use rt_abi::layouts::{Nullable, nullable_pointer};
use rt_abi::object::{header, kind};
use rt_abi::string_object::{Literal, bytes};
use rt_abi::trace::{CONSTRUCTORS, DEFAULT_LIMIT, Trace};
use rt_gc::generations::write_barrier;
use rt_gc::{Arena, CollectKind, GcParams, Heap, RootHandle};

fn fields(error: NonNull<u8>) -> &'static ErrorObject {
    // SAFETY: the tests read errors that they or a handle keep alive.
    unsafe { error.cast().as_ref() }
}

fn text(string: *mut u8) -> String {
    let string = NonNull::new(string).expect("a string");
    // SAFETY: a string of a live error.
    String::from_utf8(unsafe { bytes(string) }.to_vec()).expect("UTF-8")
}

/// The class, the name, the code and the message of an error.
fn parts(error: NonNull<u8>) -> (u32, String, String, String) {
    let error = fields(error);
    assert_eq!((error.presence, error.cause.get()), (0, Unknown::UNDEFINED));
    (error.header.type_id(), text(error.name), text(error.code), text(error.message))
}

fn expect(error: Option<NonNull<u8>>, class: ErrorClass, code: &str, message: &str) {
    let (id, name, found_code, found) = parts(error.expect("it throws"));
    assert_eq!((id, name.as_str()), (class.type_id(), class.name()));
    assert_eq!((found_code.as_str(), found.as_str()), (code, message));
}

fn an_error() -> NonNull<u8> {
    new_error(ErrorClass::Error, "ERR_TEST", "a message").expect("memory")
}

#[test]
fn a_catch_gets_the_error_that_was_thrown() {
    let _core = Core::start();
    let error = Heap::root(an_error());
    let thrown = error.object().as_ptr();
    // SAFETY: a live error, thrown inside a `catch`.
    let got = caught(|| unsafe { rt_throw(thrown) });
    assert_eq!(got, Some(error.object()));
    assert_eq!(caught(|| {}), None, "nothing is thrown");
}

#[test]
fn a_finally_runs_on_the_way_to_the_catch() {
    let _core = Core::start();
    let mut count = 0;
    let error = caught(|| {
        // SAFETY: inside a `catch`.
        finally(|| finally(|| unsafe { rt_overflow_fail() }, &mut 0), &mut count);
    });
    assert!(error.is_some());
    assert_eq!(count, 1);
    let mut unused = 0;
    finally(|| {}, &mut unused);
    assert_eq!(unused, 0);
}

#[test]
fn an_error_can_be_thrown_again() {
    let _core = Core::start();
    let outer = caught(|| {
        // SAFETY: inside a `catch`.
        let inner = caught(|| unsafe { rt_null_assertion_fail() }).expect("it throws");
        // SAFETY: as above, with the error of the inner `catch`.
        unsafe { rt_throw(inner.as_ptr()) }
    });
    expect(outer, ErrorClass::Type, "ERR_NULL_ASSERTION", "The value is null or undefined");
}

#[test]
fn an_error_in_flight_is_a_root() {
    struct Collect;
    impl Drop for Collect {
        fn drop(&mut self) {
            Heap::collect(CollectKind::Major);
        }
    }
    let _core = Core::start();
    let error = caught(|| {
        let _collects_while_it_unwinds = Collect;
        // SAFETY: inside a `catch`.
        unsafe { rt_overflow_fail() }
    });
    expect(error, ErrorClass::Range, "ERR_INT_OVERFLOW", "The result does not fit in its integer type");
    Heap::collect(CollectKind::Major);
    Heap::collect(CollectKind::Major);
    assert_eq!(Heap::stats().live_bytes, 0, "and not after its `catch`");
}

#[test]
fn a_panic_of_native_code_passes_the_catch_and_runs_the_finally() {
    let _core = Core::start();
    let mut count = 0;
    let panic = catch_unwind(AssertUnwindSafe(|| {
        caught(|| finally(|| panic!("native"), &mut count));
    }));
    assert_eq!(panic.expect_err("the panic").downcast_ref::<&str>(), Some(&"native"));
    assert_eq!(count, 1);
}

#[test]
fn each_failure_throws_its_error() {
    static NAME: Literal<5> = Literal::ascii(b"total");
    static NONE: Literal<0> = Literal::ascii(b"");
    let _core = Core::start();
    // SAFETY: each one throws inside a `catch`; the names are strings.
    unsafe {
        let cast = caught(|| rt_checked_cast_fail(300, 301));
        let other = "The value is an object of another class than the one that is asked for";
        expect(cast, ErrorClass::Type, "ERR_BAD_CAST", other);
        let none = caught(|| rt_checked_cast_fail(300, 0));
        expect(none, ErrorClass::Type, "ERR_BAD_CAST", "The value is not an object of the class that is asked for");
        let zero = caught(|| rt_div_zero_fail());
        expect(zero, ErrorClass::Range, "ERR_DIV_ZERO", "Division by zero");
        let gap = caught(|| rt_index_gap_fail(7.0, 3));
        expect(gap, ErrorClass::Range, "ERR_INDEX_GAP", "The index 7 is past the end of an array of length 3");
        for (index, shown) in [(f64::NAN, "NaN"), (0.5, "0.5"), (-1.0, "-1"), (f64::INFINITY, "Infinity")] {
            let message = format!("The index {shown} is not a whole number from 0 to 3, the length of the array");
            expect(caught(|| rt_index_gap_fail(index, 3)), ErrorClass::Range, "ERR_INDEX_GAP", &message);
        }
        let tdz = caught(|| rt_tdz_fail(NAME.object()));
        expect(tdz, ErrorClass::Reference, "ERR_TDZ", "Cannot access 'total' before initialization");
        let cast = caught(|| rt_cast_fail(NAME.object()));
        expect(cast, ErrorClass::Type, "ERR_BAD_CAST", "The value is not of the type 'total'");
        let group = caught(|| rt_group_fail(2));
        let message = "The group 2 took no part in the match: `m[2]` and `m.at(2)` give it as `undefined`";
        expect(group, ErrorClass::Type, "ERR_BAD_CAST", message);
        let some = caught(|| rt_group_fail(-1));
        let message = "A group of the match took no part: `m[i]` and `m.at(i)` give it as `undefined`";
        expect(some, ErrorClass::Type, "ERR_BAD_CAST", message);
        let property = caught(|| rt_property_type_fail(NAME.object()));
        let message = "The property 'total' holds a value that its type does not admit";
        expect(property, ErrorClass::Type, "ERR_BAD_CAST", message);
        let object = caught(|| rt_property_type_fail(NONE.object()));
        expect(object, ErrorClass::Type, "ERR_BAD_CAST", "The properties of this object are not known");
    }
}

#[test]
fn every_class_has_its_type_and_name() {
    let _core = Core::start();
    for (id, class) in (16..).zip(ErrorClass::ALL) {
        let error = new_error(class, "ERR_TEST", "").expect("memory");
        assert_eq!(parts(error), (id, class.name().to_owned(), "ERR_TEST".to_owned(), String::new()));
        assert!(fields(error).vtable.is_null() && fields(error).trace.is_null());
    }
}

/// A string of the heap, which nothing keeps.
fn a_string(text: &str) -> NonNull<u8> {
    // SAFETY: the bytes are UTF-8, and 0 is the heap.
    NonNull::new(unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), 0) }).expect("memory")
}

/// Gives `error`, which a handle keeps, a cause that nothing else keeps.
fn set_cause(error: &RootHandle, cause: Unknown) {
    let object = error.object();
    let held = cause.as_object().map_or(std::ptr::null_mut(), NonNull::as_ptr);
    // SAFETY: a live error of the heap, and a live object when the cause is one.
    unsafe {
        let fields = object.cast::<ErrorObject>().as_ptr();
        let _ = write_barrier(object, (&raw const (*fields).cause).cast(), held);
        (*fields).cause = UnknownField::new(cause);
        (*fields).presence = 1;
    }
}

#[test]
fn an_error_keeps_a_cause_that_only_it_has() {
    let _core = Core::start();
    for kind in [CollectKind::Minor, CollectKind::Major] {
        let error = Heap::root(an_error());
        let string = a_string("only here");
        set_cause(&error, Unknown::object(string));
        for _ in 0..3 {
            Heap::collect(kind);
        }
        let cause = fields(error.object()).cause.get().as_object().expect("an object");
        // SAFETY: the error keeps it.
        assert_eq!((unsafe { bytes(cause) }, unsafe { header(cause) }.type_id()), (&b"only here"[..], kind::STRING));
        // The bits of a number are no pointer.
        set_cause(&error, Unknown::number(f64::from_bits(string.addr().get() as u64)));
        Heap::collect(kind);
        assert!(fields(error.object()).cause.get().as_number().is_some());
    }
}

#[test]
fn a_stack_has_the_causes_that_are_errors() {
    let _core = Core::start();
    let error = Heap::root(an_error());
    // SAFETY: live errors.
    let text = |error: &RootHandle| unsafe { stack(error.object()) };
    for cause in [Unknown::number(5.0), Unknown::NULL, Unknown::object(a_string("why"))] {
        set_cause(&error, cause);
        assert_eq!(text(&error), "Error: a message");
    }
    let inner = new_error(ErrorClass::Range, "ERR_TEST", "inner").expect("memory");
    set_cause(&error, Unknown::object(inner));
    assert_eq!(text(&error), "Error: a message\nCaused by: RangeError: inner");
}

#[test]
fn the_error_of_a_core_without_memory_is_read_only() {
    let error = out_of_memory();
    let (id, name, code, message) = parts(error);
    assert_eq!((id, name.as_str(), code.as_str()), (18, "RangeError", "ERR_OUT_OF_MEMORY"));
    assert_eq!(message, "The core has no memory");
    // SAFETY: a static error.
    assert_eq!(unsafe { header(error) }.region(), rt_abi::header::Region::ReadOnly);
}

#[test]
fn the_error_of_a_disposal_keeps_the_one_it_takes_the_place_of() {
    let _core = Core::start();
    let error = Heap::root(an_error());
    let suppressed = Heap::root(new_error(ErrorClass::Range, "ERR_TEST", "the body").expect("memory"));
    // SAFETY: two live errors.
    let both = unsafe { rt_error_suppress(error.object().as_ptr(), suppressed.object().as_ptr()) };
    let both = Heap::root(NonNull::new(both).expect("memory"));
    let held = [error.object().as_ptr(), suppressed.object().as_ptr()];
    drop((error, suppressed));
    Heap::collect(CollectKind::Major);
    let made = fields(both.object());
    assert_eq!((made.header.type_id(), text(made.name).as_str()), (24, "SuppressedError"));
    assert_eq!(text(made.message), "An error was suppressed during disposal");
    assert_eq!(nullable_pointer(made.code), Nullable::Undefined);
    // SAFETY: the fields that a `SuppressedError` has after the common ones.
    let own: [*mut u8; 2] = unsafe { both.object().byte_add(size_of::<ErrorObject>()).cast().read() };
    assert_eq!(own, held);
    expect(NonNull::new(own[0]), ErrorClass::Error, "ERR_TEST", "a message");
    expect(NonNull::new(own[1]), ErrorClass::Range, "ERR_TEST", "the body");
}

/// Captures under `depth` more calls.
#[inline(never)]
fn capture_below(depth: usize, error: NonNull<u8>) {
    if depth == 0 {
        // SAFETY: a live error.
        unsafe { rt_error_capture(error.as_ptr()) };
    } else {
        capture_below(depth - 1, error);
    }
    std::hint::black_box(depth);
}

fn trace_of(error: NonNull<u8>) -> Vec<usize> {
    let trace = NonNull::new(fields(error).trace).expect("a trace").cast::<Trace>();
    // SAFETY: the trace of a live error: its start and `count` addresses.
    unsafe { std::slice::from_raw_parts(trace.add(1).cast().as_ptr(), trace.as_ref().count).to_vec() }
}

#[test]
fn an_error_keeps_the_return_addresses_of_its_calls() {
    let _core = Core::start();
    let error = Heap::root(an_error());
    capture_below(0, error.object());
    assert!(fields(error.object()).trace.is_null(), "nobody said where the stack is");
    let base = 0_usize;
    // SAFETY: what follows runs below this frame until the stack is null again.
    unsafe { Heap::set_stack((&raw const base).cast()) };
    capture_below(3, error.object());
    let short = trace_of(error.object());
    capture_below(5, error.object());
    let longer = trace_of(error.object());
    capture_below(100, error.object());
    let full = trace_of(error.object());
    // SAFETY: no stack.
    unsafe { Heap::set_stack(std::ptr::null()) };
    assert_eq!((longer.len(), full.len()), (short.len() + 2, DEFAULT_LIMIT + CONSTRUCTORS));
    assert_eq!(short[short.len() - 2], longer[longer.len() - 2], "the outermost call of the recursion");
    // The first ones are the calls of the runtime to the capture.
    assert!(full[8..].windows(2).all(|w| w[0] == w[1]), "the same call of the recursion");
    Heap::collect(CollectKind::Major);
    assert_eq!(trace_of(error.object()), full, "the error keeps its trace");
}

/// A loop that throws goes on while the memory lasts: to look for room for each stack would take most of its time.
#[test]
fn the_errors_of_a_full_core_do_not_collect_one_by_one() {
    let _core = Core::with(4 << 20, GcParams::default());
    rt_abi::stack::use_thread_stack();
    let error = Heap::root(an_error());
    let _arena = Arena::enter();
    while Arena::try_alloc(kind::RAW, 1 << 10).is_ok() {}
    let kept: Vec<_> = std::iter::from_fn(|| Heap::try_alloc(kind::RAW, 64).ok()).map(Heap::root).collect();
    let before = Heap::stats().major_collections;
    for _ in 0..200 {
        capture_below(0, error.object());
    }
    assert_eq!(Heap::stats().major_collections, before, "a full core has nothing to collect");
    assert!(fields(error.object()).trace.is_null(), "an error without its stack is better than none");
    drop(kept);
    Heap::collect(CollectKind::Major);
    capture_below(0, error.object());
    assert!(trace_of(error.object()).len() > 5, "there is room again");
}

#[test]
fn the_stack_of_the_thread_holds_its_objects() {
    let _core = Core::start();
    rt_abi::stack::use_thread_stack();
    let error = std::hint::black_box(an_error());
    Heap::collect(CollectKind::Major);
    expect(Some(error), ErrorClass::Error, "ERR_TEST", "a message");
    // SAFETY: a live error.
    unsafe { rt_error_capture(error.as_ptr()) };
    assert!(trace_of(error).len() > 5, "up to the start of the thread");
    std::hint::black_box(error);
}
