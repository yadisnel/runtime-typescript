//! crates: rt-std-web
//! `URLPattern` (021 FR-004). The first line is a pattern, the second one a text and a base URL. A pattern gives eight
//! parts or a reason, and the pattern that it writes again is the same one.

use rt_std_web::url_pattern::{Component, Init, Input, compile, texts};

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let (pattern, other) = text.split_once('\n').unwrap_or((text, ""));
    if let Some(texts) = texts(Input::Text(pattern, Some(other))) {
        assert_eq!(texts.len(), Component::ALL.len());
    }
    check(Input::Text(pattern, None));
    check(Input::Text(pattern, Some(other)));
    for component in Component::ALL {
        let mut init = Init::default();
        init.set(component, pattern.to_owned());
        check(Input::Init(&init));
        let _ = texts(Input::Init(&init));
    }
}

fn check(input: Input<'_>) {
    let Ok(parts) = compile(input) else { return };
    let mut again = Init::default();
    for (component, part) in Component::ALL.into_iter().zip(&parts) {
        again.set(component, part.pattern.clone());
    }
    let written = compile(Input::Init(&again)).expect("a pattern that was written is read");
    for (one, other) in parts.iter().zip(&written) {
        assert_eq!(one.pattern, other.pattern);
        assert_eq!(one.names.len(), other.names.len(), "{}", one.pattern);
    }
}
