//! crates: rt-std-web
//! `URLPattern` (021 FR-004). The first line is a pattern, the second one a text and a base URL. A pattern gives eight
//! parts or a reason, and the pattern that it writes again is the same one. The URL Standard removes the tabs and the
//! line ends of a part after the pattern was read, so `:t`, a line end and `*` are written as `:t*`, which is another
//! pattern: those texts are compiled and what they write is not compared. It removes the segments `.` and `..` of a path
//! too, so neither is a path with one that a group kept apart, as in `/{}*.`. A host may be the text `\[`, and what it
//! writes, `[`, starts an IPv6 address.

use rt_std_web::url_pattern::{Component, Init, Input, compile, texts};

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let (pattern, other) = text.split_once('\n').unwrap_or((text, ""));
    if let Some(texts) = texts(Input::Text(pattern, Some(other))) {
        assert_eq!(texts.len(), Component::ALL.len());
    }
    let is_kept = !text.contains(['\t', '\r']) && !other.contains('\n');
    check(Input::Text(pattern, None), is_kept);
    check(Input::Text(pattern, Some(other)), is_kept);
    for component in Component::ALL {
        let mut init = Init::default();
        init.set(component, pattern.to_owned());
        check(Input::Init(&init), is_kept);
        let _ = texts(Input::Init(&init));
    }
}

/// Whether a segment of `path` is `.` or `..`, which the URL Standard also reads written as `%2e`.
fn has_dots(path: &str) -> bool {
    let path = path.to_ascii_lowercase().replace("%2e", ".");
    path.split('/').any(|segment| matches!(segment, "." | ".."))
}

fn check(input: Input<'_>, is_kept: bool) {
    let Ok(parts) = compile(input) else { return };
    if !is_kept || parts.iter().any(|part| has_dots(&part.pattern) || part.pattern == "[") {
        return;
    }
    let mut again = Init::default();
    for (component, part) in Component::ALL.into_iter().zip(&parts) {
        // The constructor takes one `#` away from the start of a fragment.
        let mark = if component == Component::Hash { "#" } else { "" };
        again.set(component, format!("{mark}{}", part.pattern));
    }
    let written = compile(Input::Init(&again)).expect("a pattern that was written is read");
    for (one, other) in parts.iter().zip(&written) {
        assert_eq!(one.pattern, other.pattern);
        assert_eq!(one.names.len(), other.names.len(), "{}", one.pattern);
    }
}
