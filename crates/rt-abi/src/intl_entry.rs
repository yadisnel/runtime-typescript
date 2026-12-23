//! What `Intl` asks of the runtime (019 FR-014), over the service of `rt-std-lang` that each core has.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::borrow::Cow;
use std::cell::OnceCell;
use std::sync::OnceLock;

use rt_std_lang::intl::resolve::InvalidOptions;
use rt_std_lang::intl::service::{Data, Kind, Service};

use crate::alloc::region;
use crate::date_entry::zone;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// The code of the errors of an option, a locale or a value that `Intl` does not take.
const ERR_INTL_VALUE: &str = "ERR_INTL_VALUE";
/// What [`rt_intl_values`] gives: the canonical tags, those with texts, or the values of an option.
const CANONICAL: i32 = 0;
const SUPPORTED: i32 = 1;

/// The data of the locales of the program.
static DATA: OnceLock<Data<'static>> = OnceLock::new();

thread_local! {
    static SERVICE: OnceCell<Service<'static>> = const { OnceCell::new() };
}

/// Sets the data of the locales, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_data(data: Data<'static>) {
    assert!(DATA.set(data).is_ok(), "the data of the locales is set twice");
}

/// Sets the data of the locales from the section `.rt_locales` of the executable, before the cores start.
///
/// # Panics
///
/// When it is set already, or the section is that of another version of rt.
pub fn set_section(section: &'static [u8]) {
    set_data(Data::from_section(section).expect("the section of the locales is that of rt"));
}

/// Asks the service of this core, which is made the first time.
fn ask<R>(question: impl FnOnce(&Service<'static>) -> R) -> R {
    SERVICE.with(|service| {
        let made = service.get_or_init(|| {
            let data = DATA.get().expect("the data of the locales");
            Service::new(*data, zone().name()).expect("the data of the locales is that of rt")
        });
        question(made)
    })
}

/// The text of a string, with a replacement for each half of a pair that is alone.
///
/// # Safety
///
/// `s` is a live string, which stays while the text is used.
unsafe fn text<'s>(s: *mut u8) -> Cow<'s, str> {
    // SAFETY: the contract of this function.
    String::from_utf8_lossy(unsafe { bytes(object(s)) })
}

fn kind(number: i32) -> Kind {
    u8::try_from(number).ok().and_then(Kind::numbered).expect("a kind that std/lang has")
}

/// The string of an answer, or null with its error pending.
fn answer(answer: Result<String, InvalidOptions>, to: u8) -> *mut u8 {
    match answer {
        Ok(answer) => or_throw(string_object::from_utf8(answer.as_bytes(), region(to)), string_error),
        Err(failure) => {
            let class = match failure {
                InvalidOptions::Range(_) => ErrorClass::Range,
                InvalidOptions::Type(_) => ErrorClass::Type,
            };
            thrown(error(class, ERR_INTL_VALUE, &failure.to_string()))
        }
    }
}

unsafe extern "C" fn resolve(of: i32, locales: *mut u8, options: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_intl_resolve`.
    let (locales, options) = unsafe { (text(locales), text(options)) };
    answer(ask(|service| service.resolve(kind(of), &locales, &options)), to)
}

unsafe extern "C" fn values(about: i32, texts: *mut u8, options: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_intl_values`.
    let (texts, options) = unsafe { (text(texts), text(options)) };
    let found = ask(|service| match about {
        CANONICAL => service.canonical(&texts),
        SUPPORTED => service.supported(&texts, &options),
        _ => service.values(&texts),
    });
    answer(found, to)
}

unsafe extern "C" fn answer_to(of: i32, resolved: *mut u8, asked: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_intl_ask`.
    let (resolved, asked) = unsafe { (text(resolved), text(asked)) };
    answer(ask(|service| service.ask(kind(of), &resolved, &asked)), to)
}

unsafe extern "C" fn number(resolved: *mut u8, value: f64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_intl_number`.
    let resolved = unsafe { text(resolved) };
    answer(ask(|service| service.number(&resolved, value)), to)
}

unsafe extern "C" fn date(of: i32, resolved: *mut u8, time: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_intl_date`.
    let resolved = unsafe { text(resolved) };
    answer(ask(|service| service.date(kind(of), &resolved, time)), to)
}

throwing! {
    /// The options of a formatter: `kind` is the number of its [`Kind`], `locales` has a space after each tag, and
    /// `options` the form of `resolve::Options`.
    fn rt_intl_resolve(kind: i32, locales: *mut u8, options: *mut u8, region: u8) -> *mut u8 = resolve;
}
throwing! {
    /// The canonical form of the tags of `texts` when `about` is 0, those with texts of their own when it is 1, and
    /// the values that the option `texts` takes when it is 2, with a space after each.
    fn rt_intl_values(about: i32, texts: *mut u8, options: *mut u8, region: u8) -> *mut u8 = values;
}
throwing! {
    /// What `Service::ask` answers to `question`.
    fn rt_intl_ask(kind: i32, resolved: *mut u8, question: *mut u8, region: u8) -> *mut u8 = answer_to;
}
throwing! {
    /// The text of a number.
    fn rt_intl_number(resolved: *mut u8, value: f64, region: u8) -> *mut u8 = number;
}
throwing! {
    /// The text of an instant, in milliseconds.
    fn rt_intl_date(kind: i32, resolved: *mut u8, time: i64, region: u8) -> *mut u8 = date;
}

/// The order of two texts: -1, 0 or 1.
///
/// # Panics
///
/// When `resolved` is not what `rt_intl_resolve` gave for a `Collator`. It ends the process.
///
/// # Safety
///
/// The three are live strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_intl_compare(resolved: *mut u8, a: *mut u8, b: *mut u8) -> i32 {
    // SAFETY: the contract of this function.
    let (resolved, a, b) = unsafe { (text(resolved), text(a), text(b)) };
    let order = ask(|service| service.compare(&resolved, &a, &b));
    order.expect("the options of a collator") as i32
}

/// The functions of this module.
pub(crate) fn intl_entry_points() -> [EntryPoint; 6] {
    named![rt_intl_ask, rt_intl_compare, rt_intl_date, rt_intl_number, rt_intl_resolve, rt_intl_values]
}
