//! The entry points of `Intl`, with all the data of CLDR.

use std::ptr::NonNull;

use rt_abi::entry::rt_string_from_utf8;
use rt_abi::error::ErrorObject;
use rt_abi::intl_entry::{
    rt_intl_ask, rt_intl_compare, rt_intl_date, rt_intl_number, rt_intl_resolve, rt_intl_values, set_data, set_section,
};
use rt_abi::string_object::bytes;
use rt_cldr::{BUNDLES, COLLATION_LOCALES, COLLATION_ROOT};
use rt_std_lang::intl::service::{Data, Kind};

use crate::common::Core;
use crate::frames::caught;

const HEAP: u8 = 0;

fn live(s: *mut u8) -> NonNull<u8> {
    NonNull::new(s).expect("a string")
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

/// The code of the error that `f` throws.
fn code(mut f: impl FnMut() -> *mut u8) -> String {
    let error = caught(|| _ = f()).expect("an error");
    // SAFETY: a live error, whose code is a live string.
    unsafe { text(error.cast::<ErrorObject>().as_ref().code) }
}

fn text(s: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(live(s)) }.to_vec()).expect("a text")
}

#[test]
fn intl_answers_with_the_data_of_the_program() {
    const DATA: Data<'static> =
        Data { bundles: BUNDLES, collation_root: COLLATION_ROOT, collation_locales: COLLATION_LOCALES, usual: "en-US" };
    let _core = Core::start();
    set_section(DATA.to_section().leak());
    assert!(std::panic::catch_unwind(|| set_data(DATA)).is_err(), "the data is set once");
    let resolve = |kind: Kind, locales: &str| {
        // SAFETY: live strings.
        unsafe { rt_intl_resolve(kind as i32, string(locales), string(""), HEAP) }
    };
    let number = text(resolve(Kind::Number, "es "));
    let time = text(resolve(Kind::Date, "es "));
    let order = text(resolve(Kind::Collator, "sv "));
    // SAFETY: live strings.
    unsafe {
        assert_eq!(text(rt_intl_number(string(&number), 12_345.5, HEAP)), "12.345,5");
        assert_eq!(text(rt_intl_date(Kind::Date as i32, string(&time), 0, HEAP)), "1/1/1970");
        assert_eq!(text(rt_intl_ask(Kind::Number as i32, string(&number), string("r1\u{1f}2"), HEAP)), "1-2");
        assert_eq!(rt_intl_compare(string(&order), string("z"), string("ö")), -1);
        assert_eq!(rt_intl_compare(string(&order), string("ö"), string("z")), 1);
        assert_eq!(rt_intl_compare(string(&order), string("ö"), string("o\u{308}")), 0);
        assert_eq!(text(rt_intl_values(0, string("en-us "), string(""), HEAP)), "en-US ");
        assert_eq!(text(rt_intl_values(1, string("es qq "), string(""), HEAP)), "es ");
        assert!(text(rt_intl_values(2, string("unit"), string(""), HEAP)).starts_with("acre "));
        for (locales, options) in
            [("es_MX ", ""), ("es ", "style\u{1f}loud\u{1e}"), ("es ", "style\u{1f}currency\u{1e}")]
        {
            let failure = code(|| rt_intl_resolve(Kind::Number as i32, string(locales), string(options), HEAP));
            assert_eq!(failure, "ERR_INTL_VALUE", "{locales}{options}");
        }
    }
}
