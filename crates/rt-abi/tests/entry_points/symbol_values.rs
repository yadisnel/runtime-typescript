//! The symbols as values (010 T033).

use crate::common::Core;
use crate::frames::caught;
use rt_abi::entry::rt_string_from_utf8;
use rt_abi::error::ErrorObject;
use rt_abi::layouts::undefined;
use rt_abi::object::{header, kind};
use rt_abi::string_object::{Literal, bytes};
use rt_abi::symbol::{SymbolObject, WELL_KNOWN, rt_symbol_convert_fail, rt_symbol_known, rt_symbol_new};
use rt_gc::{CollectKind, Heap};
use std::ptr::NonNull;

fn description(symbol: *mut u8) -> *mut u8 {
    let symbol = NonNull::new(symbol).expect("a symbol");
    // SAFETY: a live symbol.
    unsafe {
        assert_eq!(header(symbol).type_id(), kind::SYMBOL);
        symbol.cast::<SymbolObject>().as_ref().description
    }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    unsafe { String::from_utf8_lossy(bytes(NonNull::new(string).expect("a string"))).into_owned() }
}

#[test]
fn each_well_known_symbol_is_one_object_with_its_name() {
    for (which, name) in (0..).zip(WELL_KNOWN) {
        assert_eq!(text(description(rt_symbol_known(which))), *name);
        assert_eq!(rt_symbol_known(which), rt_symbol_known(which));
    }
    assert!(WELL_KNOWN.is_sorted());
    assert_ne!(rt_symbol_known(0), rt_symbol_known(1));
}

#[test]
fn a_symbol_keeps_what_describes_it() {
    let _core = Core::start();
    let name = "a key of the heap";
    // SAFETY: the bytes of a text, the live string they make, and `undefined`.
    let (symbol, bare) =
        unsafe { (rt_symbol_new(rt_string_from_utf8(name.as_ptr(), name.len(), 0)), rt_symbol_new(undefined())) };
    let handles = [symbol, bare].map(|made| Heap::root(NonNull::new(made).expect("a symbol")));
    Heap::collect(CollectKind::Major);
    Heap::collect(CollectKind::Major);
    assert_eq!(text(description(symbol)), "a key of the heap");
    assert_eq!(description(bare), undefined());
    drop(handles);
    Heap::collect(CollectKind::Major);
    Heap::collect(CollectKind::Major);
    assert_eq!(Heap::stats().live_bytes, 0);
}

#[test]
fn two_symbols_with_one_description_are_two() {
    static NAME: Literal<3> = Literal::ascii(b"key");
    let _core = Core::start();
    // SAFETY: a string of the program.
    let [one, other] = [(); 2].map(|()| unsafe { rt_symbol_new(NAME.object()) });
    assert_ne!(one, other);
    assert_eq!(description(one), description(other));
}

#[test]
fn a_symbol_is_no_string_and_no_number() {
    let _core = Core::start();
    for (is_number, kind) in [(0, "string"), (1, "number")] {
        // SAFETY: it throws inside a `catch`.
        let error = caught(|| unsafe { rt_symbol_convert_fail(is_number) }).expect("an error");
        // SAFETY: a live error, which the test reads at once.
        let error = unsafe { error.cast::<ErrorObject>().as_ref() };
        assert_eq!(text(error.name), "TypeError");
        assert_eq!(text(error.code), "ERR_SYMBOL_CONVERSION");
        assert_eq!(text(error.message), format!("Cannot convert a Symbol value to a {kind}"));
    }
}
