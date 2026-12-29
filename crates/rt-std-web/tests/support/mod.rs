//! The JSON files of the Web Platform Tests in `tests/data/wpt`, from the commit that `fetch-pinned.sh` names.

use rt_json_core::{Value, parse};

/// The value of `text`, where a lone surrogate is U+FFFD, which is what the web makes of it before a URL is read.
pub fn json(text: &str) -> Value {
    let unit = |at: usize| {
        let escape = text.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(escape, 16).ok()
    };
    let is_high = |unit: Option<u16>| unit.is_some_and(|unit| (0xD800..0xDC00).contains(&unit));
    let is_low = |unit: Option<u16>| unit.is_some_and(|unit| (0xDC00..0xE000).contains(&unit));
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    while at < text.len() {
        let here = unit(at);
        let (taken, written) = if is_high(here) && is_low(unit(at + 6)) {
            (12, &text[at..at + 12])
        } else if is_high(here) || is_low(here) {
            (6, "\\uFFFD")
        } else if text[at..].starts_with("\\\\") {
            (2, "\\\\")
        } else {
            let len = text[at..].chars().next().unwrap().len_utf8();
            (len, &text[at..at + len])
        };
        out.push_str(written);
        at += taken;
    }
    parse(out.as_bytes()).unwrap()
}

/// The cases of a list, without the comments among them.
pub fn cases(list: &Value) -> Vec<&Value> {
    let cases: Vec<&Value> = list.as_array().unwrap().iter().filter(|case| case.as_str().is_none()).collect();
    assert!(!cases.is_empty());
    cases
}

/// The text of the field `name` of a case; nothing when it is `null` or missing.
pub fn field<'a>(case: &'a Value, name: &str) -> Option<&'a str> {
    case.get(name).and_then(Value::as_str)
}
