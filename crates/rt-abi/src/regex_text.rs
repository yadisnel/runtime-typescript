//! The text of a search, as the engines of regular expressions read it. A loop over the matches of a text makes a call for
//! each one, so what a call needs of all the text is kept for the next one.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use rt_gc::header::Region;
use rt_gc::object::header;
use rt_std_lang::wtf8;
use rt_std_text::regex::Subject;

use crate::string::FLAG_UNITS_KEPT;
use crate::string_methods::Str;
use crate::string_object::{StringObject, bytes, fields};

/// The units of a text that are made again in each call, since they are few.
const SHORT: u32 = 256;

/// The UTF-16 units of a string. Its flag says that the string at that address is still the same one: a new string has
/// flags of its own.
struct Kept {
    string: NonNull<u8>,
    units: Rc<[u16]>,
}

thread_local! {
    /// Those of the last long text that is not ASCII.
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// What `search` gives for the text of `string`.
///
/// # Safety
///
/// `string` is a live string, and it stays alive until this ends.
pub(crate) unsafe fn searched<T>(string: NonNull<u8>, search: impl FnOnce(Subject<'_>) -> T) -> T {
    // SAFETY: the caller's contract.
    let text = unsafe { Str::new(string) };
    if let Some(ascii) = text.utf8().filter(|_| text.is_ascii()) {
        return search(Subject::ascii(ascii));
    }
    // SAFETY: the caller's contract.
    let units = || unsafe { units_of(string) };
    let place = |unit: usize| {
        let unit = u32::try_from(unit).ok().filter(|unit| *unit <= text.length())?;
        Some(text.place(unit))
    };
    search(Subject::known(text.bytes(), &units, &place))
}

/// The UTF-16 units of a string.
///
/// # Safety
///
/// `string` is a live string.
unsafe fn units_of(string: NonNull<u8>) -> Rc<[u16]> {
    // SAFETY: the caller's contract.
    let (text, length, flags) = unsafe { (bytes(string), fields(string).utf16_length, fields(string).flags) };
    let known = KEPT.with_borrow(|kept| {
        let kept = kept.as_ref().filter(|kept| flags & FLAG_UNITS_KEPT != 0 && kept.string == string)?;
        Some(Rc::clone(&kept.units))
    });
    if let Some(units) = known {
        return units;
    }
    let units: Rc<[u16]> = wtf8::units(text).collect();
    // SAFETY: the caller's contract; only a string of the heap or of an arena is written, by its own core.
    unsafe {
        if length > SHORT && header(string).region() != Region::ReadOnly {
            (*string.cast::<StringObject>().as_ptr()).flags = flags | FLAG_UNITS_KEPT;
            KEPT.replace(Some(Kept { string, units: Rc::clone(&units) }));
        }
    }
    units
}
