//! crates: rtc-content
//! The head of a file of content (069 FR-003): any text gives its parts or a problem with a place in the text.

use rtc_content::frontmatter::split;

pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let lines = text.split('\n').count();
    match split(text) {
        Ok(content) => {
            assert!(text.ends_with(content.body) && content.line <= lines);
            assert_eq!(content.body.split('\n').count(), lines - (content.line - 1));
        }
        Err(problem) => assert!(problem.line <= lines && problem.column > 0, "{problem:?}"),
    }
}
