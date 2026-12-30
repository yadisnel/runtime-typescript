//! The properties of text.

use rt_raster::skia::Color;

use super::{Read, said, set, word};
use crate::error::Error;
use crate::number::{color, length, list, number, pixels};

/// The height of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// What the font says.
    Normal,
    /// Times the size of the text.
    Times(f32),
    Px(f32),
}

/// The side to which the lines go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
    Left,
    Center,
    Right,
}

/// A change of the letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Same,
    Upper,
    Lower,
    /// The first letter of each word is a capital one.
    Capital,
}

/// What `white-space` keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    /// Whether the spaces and the ends of the lines are as they were written.
    pub is_kept: bool,
    /// Whether a line that does not fit breaks.
    pub wraps: bool,
}

const SPACES: [(&str, Space); 4] = [
    ("normal", Space { is_kept: false, wraps: true }),
    ("nowrap", Space { is_kept: false, wraps: false }),
    ("pre", Space { is_kept: true, wraps: false }),
    ("pre-wrap", Space { is_kept: true, wraps: true }),
];
const ALIGNS: [(&str, Align); 5] = [
    ("start", Align::Start),
    ("end", Align::End),
    ("left", Align::Left),
    ("center", Align::Center),
    ("right", Align::Right),
];
const CASES: [(&str, Case); 4] =
    [("none", Case::Same), ("uppercase", Case::Upper), ("lowercase", Case::Lower), ("capitalize", Case::Capital)];
/// Whether there is a line under the text and one through it.
const DECORATIONS: [(&str, [bool; 2]); 3] =
    [("none", [false, false]), ("underline", [true, false]), ("line-through", [false, true])];

/// The style of text, which an element takes from the one around it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub color: Color,
    /// The families in lower case, by preference.
    pub families: Vec<String>,
    pub size: f32,
    pub weight: f32,
    pub is_italic: bool,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub align: Align,
    pub case: Case,
    /// Whether there is a line under the text and one through it.
    pub decoration: [bool; 2],
    pub space: Space,
    pub is_right_to_left: bool,
    /// Whether what does not fit ends with an ellipsis. Not inherited.
    pub has_ellipsis: bool,
    /// The most lines. Not inherited.
    pub clamp: Option<usize>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            families: Vec::new(),
            size: 16.0,
            weight: 400.0,
            is_italic: false,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            align: Align::Start,
            case: Case::Same,
            decoration: [false, false],
            space: SPACES[0].1,
            is_right_to_left: false,
            has_ellipsis: false,
            clamp: None,
        }
    }
}

impl TextStyle {
    /// What an element inside takes.
    pub fn inherited(&self) -> Self {
        Self { has_ellipsis: false, clamp: None, ..self.clone() }
    }

    /// The style of a `span` inside a line, which takes only the properties of text.
    pub fn of_span(properties: &[(String, String)], outer: &Self) -> Result<Self, Error> {
        let mut style = outer.inherited();
        style.read_first(properties)?;
        for (name, value) in properties {
            said(style.read(name, value.trim()), name, value)?;
        }
        Ok(style)
    }

    /// Reads the size and the colour, on which other properties depend wherever they are.
    pub(super) fn read_first(&mut self, properties: &[(String, String)]) -> Result<(), Error> {
        let outer = self.clone();
        for (name, value) in properties {
            let text = value.trim();
            let read = match name.as_str() {
                "font-size" => {
                    let size = length(text, outer.size).and_then(|size| size.of(Some(outer.size)));
                    set(&mut self.size, size.filter(|size| *size > 0.0))
                }
                "color" => set(&mut self.color, color(text, outer.color)),
                _ => continue,
            };
            said(read, name, value)?;
        }
        Ok(())
    }

    pub(super) fn read(&mut self, name: &str, value: &str) -> Read {
        match name {
            // They were read before the others.
            "font-size" | "color" => Read::Done,
            "font-family" => {
                let families = list(value, ',').into_iter().map(|family| {
                    let family = family.trim_matches(['"', '\'']);
                    (!family.is_empty()).then(|| family.to_lowercase())
                });
                set(&mut self.families, families.collect())
            }
            "font-weight" => {
                let weight = word(value, &[("normal", 400.0), ("bold", 700.0)]).or_else(|| number(value));
                set(&mut self.weight, weight.filter(|weight| (1.0..=1000.0).contains(weight)))
            }
            "font-style" => set(&mut self.is_italic, word(value, &[("normal", false), ("italic", true)])),
            "line-height" => set(&mut self.line_height, self.height(value)),
            "letter-spacing" if value == "normal" => set(&mut self.letter_spacing, Some(0.0)),
            "letter-spacing" => set(&mut self.letter_spacing, pixels(value, self.size)),
            "text-align" => set(&mut self.align, word(value, &ALIGNS)),
            "text-transform" => set(&mut self.case, word(value, &CASES)),
            "text-decoration" => set(&mut self.decoration, word(value, &DECORATIONS)),
            "white-space" => set(&mut self.space, word(value, &SPACES)),
            "text-overflow" => set(&mut self.has_ellipsis, word(value, &[("clip", false), ("ellipsis", true)])),
            "line-clamp" if value == "none" => set(&mut self.clamp, Some(None)),
            "line-clamp" => set(&mut self.clamp, value.parse().ok().filter(|lines| *lines > 0).map(Some)),
            "direction" => set(&mut self.is_right_to_left, word(value, &[("ltr", false), ("rtl", true)])),
            _ => Read::Unknown,
        }
    }

    fn height(&self, value: &str) -> Option<LineHeight> {
        if value == "normal" {
            return Some(LineHeight::Normal);
        }
        let height = match number(value) {
            Some(times) => LineHeight::Times(times),
            None => LineHeight::Px(length(value, self.size)?.of(Some(self.size))?),
        };
        let (LineHeight::Times(size) | LineHeight::Px(size)) = height else { return None };
        (size >= 0.0).then_some(height)
    }
}
