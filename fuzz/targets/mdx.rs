//! crates: rtc-content rtc-syntax
//! MDX (069 FR-002): any text gives a module without errors of syntax, or a problem with a line of the text.

use rtc_content::Options;
use rtc_content::mdx::module;
use rtc_syntax::parse::{FileKind, parse_whole};

/// The longest text. The code of a text is read once for each brace that may be its end.
const MAX: usize = 4 << 10;

pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    if text.len() > MAX {
        return;
    }
    let lines = text.replace("\r\n", "\n").split(['\n', '\r']).count();
    match module(text, Options::mdx(), None) {
        Ok(made) => {
            assert!(parse_whole(&made.code, FileKind::Tsx).is_some(), "{}", made.code);
            for line in 1..=made.code.lines().count() {
                assert!((1..=lines).contains(&made.source_line(line)), "{line} of {}", made.code);
            }
        }
        Err(problem) => assert!((1..=lines).contains(&problem.line), "{problem:?}"),
    }
}
