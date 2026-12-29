//! The boxes of `layout.txt` and `scenes.txt`, and the fonts that both have.

use super::{Element, Font, Kind, Node};

const FONT: &[u8] = include_bytes!("../../../rt-raster/tests/shape/fonts/rb_custom/PT_Sans-Caption-Web-Regular.ttf");
const ARABIC: &[u8] = include_bytes!("../../../rt-raster/tests/shape/fonts/text-rendering-tests/ArefRuqaa-Wasm.ttf");
const CJK: &[u8] = include_bytes!("../../../rt-raster/tests/shape/fonts/rb_custom/NotoSansCJK.subset1.otf");
const PICTURE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="20" height="20" fill="#f80"/><circle cx="30" cy="10" r="10" fill="#08f"/></svg>"##;

pub struct Case<'c> {
    pub depth: usize,
    pub text: &'c str,
}

/// The box that `line` writes.
pub fn read(line: &str) -> Case<'_> {
    Case { depth: (line.len() - line.trim_start().len()) / 2, text: line.trim() }
}

/// The elements of the lines from `cases`, which are at `depth`.
pub fn elements(cases: &[Case<'_>], depth: usize) -> Vec<Node> {
    let starts: Vec<usize> = (0..cases.len()).filter(|n| cases[*n].depth == depth).collect();
    let ends = starts.iter().skip(1).copied().chain([cases.len()]);
    let one = |(start, end): (&usize, usize)| {
        let case = &cases[*start];
        if let Some(text) = case.text.strip_prefix('"') {
            return Node::Text(text.trim_end_matches('"').to_owned());
        }
        let style: Vec<(&str, &str)> = case.text.split("; ").filter_map(|part| part.split_once(": ")).collect();
        let kind = match case.text.split_once(';').map_or(case.text, |(first, _)| first) {
            "img" => Kind::Image(PICTURE.to_vec()),
            "span" => Kind::Span,
            _ => Kind::Box,
        };
        Node::Element(Element::new(kind, &style, elements(&cases[start + 1..end], depth + 1)))
    };
    starts.iter().zip(ends).map(one).collect()
}

/// The fonts, in the order in which a text asks them.
pub fn fonts() -> [Font<'static>; 3] {
    [("Test", FONT), ("Arabic", ARABIC), ("CJK", CJK)].map(|(family, data)| Font {
        family,
        weight: 400,
        is_italic: false,
        data,
    })
}
