//! crates: rtc-content
//! Markdown (069 FR-002): any text has events, each thing that opens closes in its order, and with the usual options its
//! HTML has no tag that the text wrote.

use rtc_content::{Event, Options, Tags, parse, to_html};

/// The tags that Markdown makes.
const MADE: [&str; 36] = [
    "a", "blockquote", "br", "code", "del", "div", "em", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "img", "input", "li",
    "ol", "p", "pre", "section", "span", "strong", "sup", "table", "tbody", "td", "th", "thead", "tr", "ul", "details",
    "summary", "dl", "dt", "dd",
];

fn is_balanced(events: &[Event]) -> bool {
    let mut open = Vec::new();
    let closes = events.iter().all(|event| match event {
        Event::Start(tag) => {
            open.push(tag);
            true
        }
        Event::End(tag) => open.pop() == Some(tag),
        _ => true,
    });
    closes && open.is_empty()
}

pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let whole = Options { tags: Tags::Html, ..Options::default() };
    assert!(is_balanced(&parse(text, whole)));
    let html = to_html(&parse(text, Options::default()), Options::default());
    for tag in html.split('<').skip(1) {
        let name = tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
        assert!(MADE.contains(&name), "<{tag}");
    }
}
