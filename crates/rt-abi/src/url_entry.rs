//! The functions of `URL` and `URLSearchParams`, which `rt-std-web` computes. An object of the program holds
//! the text of its URL: each function reads it again, and nothing of the runtime stays behind.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::borrow::Cow;
use std::ptr::NonNull;

use rt_gc::object::kind;
use rt_std_lang::wtf8::code_points;
use rt_std_web::multipart::{self, Limits};
use rt_std_web::url::{Part, Url, form_pairs, form_text, is_written, places};
use rt_std_web::url_pattern::{Component, Init, Input, compile, texts};

use crate::alloc::{new_array, region};
use crate::array::Array;
use crate::bytes::bytes_of;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string_methods::{list_of, new_string, strings_of};
use crate::string_object::{MakeError, bytes};
use crate::unwind::throwing;

/// An element of 8 bytes that is no pointer.
const NUMBERS: (u32, u32) = (kind::RAW, 8);
/// The two ends of each part of a URL.
const ENDS: usize = 2 * Part::ALL.len();
/// What a body that a program has in memory may have: anything.
const WHOLE: Limits = Limits { parts: usize::MAX, files: usize::MAX, part_bytes: usize::MAX };

/// The text of a string as the web takes it: a lone surrogate is U+FFFD.
///
/// # Safety
///
/// `string` is a live string during `'a`.
pub(crate) unsafe fn text<'a>(string: *mut u8) -> Cow<'a, str> {
    // SAFETY: the caller's contract.
    let bytes = unsafe { bytes(object(string)) };
    std::str::from_utf8(bytes).map_or_else(
        |_| code_points(bytes).map(|point| char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER)).collect(),
        Cow::Borrowed,
    )
}

unsafe extern "C" fn parse(s: *mut u8, base: *mut u8, has_base: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_parse`.
    let (s, base) = unsafe { (text(s), text(base)) };
    if has_base == 0 && is_written(&s) {
        return or_throw(new_string(s.as_bytes(), region(to)), string_error);
    }
    let url = if has_base == 0 {
        Url::parse(&s, None)
    } else {
        Url::parse(&base, None).and_then(|base| Url::parse(&s, Some(&base)))
    };
    let href = url.map(|url| url.to_string()).unwrap_or_default();
    or_throw(new_string(href.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn ends(href: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_places`.
    let href = unsafe { text(href) };
    let made = || -> Result<NonNull<u8>, MakeError> {
        let list = new_array(kind::ARRAY, NUMBERS, i64::try_from(ENDS).unwrap_or(i64::MAX), region(to))?;
        let array = list.cast::<Array>().as_ptr();
        let ends = places(&href).into_iter().flat_map(|place| [place.start, place.end]);
        for (at, end) in ends.enumerate() {
            // A string has less than 2^32 units.
            let end = u32::try_from(end).map_or(f64::MAX, f64::from).to_ne_bytes();
            // SAFETY: a new array with room for the ends of every part.
            unsafe { (*array).elements.cast::<[u8; size_of::<f64>()]>().add(at).write(end) };
        }
        // SAFETY: the numbers up to the capacity are written.
        unsafe { (*array).length = i64::try_from(ENDS).unwrap_or(i64::MAX) };
        Ok(list)
    };
    or_throw(made(), string_error)
}

unsafe extern "C" fn set(href: *mut u8, part: i64, value: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_set`.
    let (href, value) = unsafe { (text(href), text(value)) };
    let changed = Url::parse(&href, None).map(|mut url| {
        match usize::try_from(part).ok().and_then(|part| Part::ALL.get(part)) {
            Some(part) => url.set(*part, &value),
            None => url.set_query(&value),
        }
        url.to_string()
    });
    let changed = changed.as_deref().unwrap_or(&href);
    or_throw(new_string(changed.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn origin(href: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_origin`.
    let href = unsafe { text(href) };
    let origin = Url::parse(&href, None).map(|url| url.origin()).unwrap_or_default();
    or_throw(new_string(origin.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn pairs(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_form_pairs`.
    let s = unsafe { text(s) };
    let texts: Vec<String> = form_pairs(&s).into_iter().flat_map(|(name, value)| [name, value]).collect();
    or_throw(list_of(&texts, region(to)), string_error)
}

/// The six texts of each part of the form in `body`, whose first byte is the byte `start` of its array.
fn texts_of(body: &[u8], start: usize, kind: &str) -> Option<Vec<String>> {
    let parts = multipart::parse(body, &multipart::boundary(kind)?, WHOLE).ok()?;
    let base = body.as_ptr().addr();
    let texts = parts.into_iter().flat_map(|part| {
        let first = start + (part.body.as_ptr().addr() - base);
        // A file that does not say its type is a plain text (Fetch, "multipart/form-data parser").
        let (is_file, ty) = if part.filename.is_some() { ("file", "text/plain") } else { ("", "") };
        [
            part.name,
            is_file.to_owned(),
            part.filename.unwrap_or_default(),
            part.content_type.unwrap_or_else(|| ty.to_owned()),
            first.to_string(),
            (first + part.body.len()).to_string(),
        ]
    });
    Some(texts.collect())
}

unsafe extern "C" fn parts(bytes: *mut u8, start: i64, end: i64, kind: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_form_parts`.
    let (bytes, kind) = unsafe { (&*bytes_of(object(bytes)), text(kind)) };
    let place = |value: i64| usize::try_from(value).expect("rt: compiled code passed a negative place");
    let (start, end) = (place(start), place(end));
    let texts = texts_of(&bytes[start..end], start, &kind).unwrap_or_else(|| vec![String::new()]);
    or_throw(list_of(&texts, region(to)), string_error)
}

unsafe extern "C" fn written(list: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_form_text`.
    let texts: Vec<Cow<'_, str>> =
        unsafe { strings_of(object(list)).iter().map(|string| text(string.as_ptr())).collect() };
    let (pairs, _) = texts.as_chunks::<2>();
    let form = form_text(pairs.iter().map(|[name, value]| (&**name, &**value)));
    or_throw(new_string(form.as_bytes(), region(to)), string_error)
}

/// What a program gives to a `URLPattern`: a list with the name of each part and its text. The name is `text` for the
/// text of a whole URL, and `base` for the base URL.
///
/// # Safety
///
/// `list` is a live array of strings.
unsafe fn with_input<T>(list: *mut u8, take: impl FnOnce(Input<'_>) -> T) -> T {
    // SAFETY: the caller's contract.
    let given: Vec<Cow<'_, str>> =
        unsafe { strings_of(object(list)).iter().map(|string| text(string.as_ptr())).collect() };
    let (pairs, _) = given.as_chunks::<2>();
    let (mut whole, mut init) = (None, Init::default());
    for [name, value] in pairs {
        match (&**name, Component::named(name)) {
            (_, Some(component)) => init.set(component, value.to_string()),
            ("text", None) => whole = Some(value),
            _ => init.base = Some(value.to_string()),
        }
    }
    take(whole.map_or(Input::Init(&init), |whole| Input::Text(whole, init.base.as_deref())))
}

unsafe extern "C" fn pattern(list: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_pattern`.
    let compiled = unsafe { with_input(list, compile) };
    let made: Vec<String> = match compiled {
        Ok(parts) => parts
            .into_iter()
            .flat_map(|part| {
                let has_groups = if part.has_regexp_groups { "groups" } else { "" };
                [part.pattern, part.regex, part.names.join(" "), has_groups.to_owned()]
            })
            .collect(),
        Err(invalid) => vec![invalid.to_string()],
    };
    or_throw(list_of(&made, region(to)), string_error)
}

unsafe extern "C" fn pattern_input(list: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_url_pattern_input`.
    let texts = unsafe { with_input(list, texts) }.unwrap_or_default();
    or_throw(list_of(&texts, region(to)), string_error)
}

throwing! {
    /// The text of the URL that `s` is, from the URL `base` when `has_base` is not 0; empty when it is none.
    fn rt_url_parse(s: *mut u8, base: *mut u8, has_base: u8, region: u8) -> *mut u8 = parse;
}
throwing! {
    /// The two ends of each part of the URL `href` in its own text.
    fn rt_url_places(href: *mut u8, region: u8) -> *mut u8 = ends;
}
throwing! {
    /// The text of the URL `href` with `value` in the part `part`, or in its whole query when it is no part.
    fn rt_url_set(href: *mut u8, part: i64, value: *mut u8, region: u8) -> *mut u8 = set;
}
throwing! {
    /// The origin of the URL `href`.
    fn rt_url_origin(href: *mut u8, region: u8) -> *mut u8 = origin;
}
throwing! {
    /// The names and the values of the form `s`, one after the other.
    fn rt_form_pairs(s: *mut u8, region: u8) -> *mut u8 = pairs;
}
throwing! {
    /// The parts of the `multipart/form-data` of type `kind` in the bytes from `start` to `end`: the name of each, a
    /// text that is empty when it is no file, the name of the file, its type and the two ends of its value. A list with
    /// an empty text when the body is malformed.
    fn rt_form_parts(bytes: *mut u8, start: i64, end: i64, kind: *mut u8, region: u8) -> *mut u8 = parts;
}
throwing! {
    /// The form with these names and values.
    fn rt_form_text(list: *mut u8, region: u8) -> *mut u8 = written;
}

throwing! {
    /// The pattern of a URL whose parts `list` has, each after its name: for each part of a URL, its pattern, its
    /// regular expression, the names of its groups with spaces between them, and a text that is empty when it has no
    /// regular expression of its own. A list with only the reason when it is no pattern.
    fn rt_url_pattern(list: *mut u8, region: u8) -> *mut u8 = pattern;
}
throwing! {
    /// The text of each part of the URL whose parts `list` has, each after its name. An empty list when it is no URL.
    fn rt_url_pattern_input(list: *mut u8, region: u8) -> *mut u8 = pattern_input;
}

pub(crate) fn url_entry_points() -> [EntryPoint; 9] {
    named![
        rt_form_pairs,
        rt_form_parts,
        rt_form_text,
        rt_url_origin,
        rt_url_parse,
        rt_url_pattern,
        rt_url_pattern_input,
        rt_url_places,
        rt_url_set
    ]
}
