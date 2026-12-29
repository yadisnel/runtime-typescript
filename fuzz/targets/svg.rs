//! crates: rtc-assets
//! The SVG files of a project (045 FR-003): any file gives an SVG or a problem, and what is written is read again and does
//! not change.

use rtc_assets::svg::svg;

pub fn fuzz(data: &[u8]) {
    let Ok(first) = svg(data) else { return };
    assert!(first.text.len() <= data.len());
    assert_eq!(svg(first.text.as_bytes()).as_ref(), Ok(&first));
}
