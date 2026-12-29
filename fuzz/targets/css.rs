//! crates: rtc-assets
//! The sheets of a project (045 FR-004): any text gives a sheet or problems inside it, and what is written is read again
//! and does not change, with the names of a CSS module too.

use rtc_assets::css::{parse, print, scoped};

/// `text` read and written.
fn again(text: &str) -> String {
    print(&parse(text).unwrap_or_else(|problems| panic!("{text:?}: {problems:?}")))
}

pub fn fuzz(data: &[u8]) {
    let Ok(source) = std::str::from_utf8(data) else { return };
    match parse(source) {
        Ok(sheet) => {
            let printed = print(&sheet);
            assert_eq!(again(&printed), printed, "{source:?}");
            let own = print(&scoped(sheet, "_a1b2c3").sheet);
            assert_eq!(again(&own), own, "{source:?}");
        }
        Err(problems) => {
            assert!(!problems.is_empty());
            for problem in problems {
                assert!(source.get(problem.start..problem.end).is_some(), "{source:?}: {problem:?}");
            }
        }
    }
}
