//! What an element says of itself, after reading its properties.

mod boxes;
mod text;

use rt_raster::skia::Color;

use crate::error::Error;
use crate::gradient::Gradient;
use crate::number::Length;

pub use text::{Align, Case, LineHeight, TextStyle};

/// What a group of properties says of one that it is given.
#[derive(Clone, Copy)]
enum Read {
    /// The property is of another group.
    Unknown,
    /// The value is wrong.
    Wrong,
    Done,
}

/// Puts what was read of a value in its place, which goes last so that reading the value may look at the whole style.
fn set<T>(value: Option<T>, place: &mut T) -> Read {
    match value {
        Some(value) => {
            *place = value;
            Read::Done
        }
        None => Read::Wrong,
    }
}

/// The value of the word `text`.
fn word<T: Copy>(text: &str, words: &[(&str, T)]) -> Option<T> {
    words.iter().find(|(word, _)| *word == text).map(|(_, value)| *value)
}

/// How the children of a box go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// One under the other, with the text between them in lines.
    Block,
    Flex,
    /// It is not in the image.
    None,
}

/// Where what is left of a line goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The start of the line, which `row-reverse` changes.
    Start,
    End,
    /// The start of the text, which it does not change.
    TextStart,
    TextEnd,
    Center,
    Between,
    Around,
    Evenly,
    Stretch,
}

/// Which lines a box makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    One,
    Many,
    /// Many, the first one at the end.
    Reverse,
}

/// How a picture fills its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Fill,
    Contain,
    Cover,
}

/// The width of each side in pixels and its colour, from the top as a clock goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: [f32; 4],
    pub is_solid: [bool; 4],
    pub color: [Option<Color>; 4],
}

impl Border {
    /// The width of the sides that are drawn.
    pub fn widths(&self) -> [f32; 4] {
        [0, 1, 2, 3].map(|side| if self.is_solid[side] { self.width[side] } else { 0.0 })
    }
}

/// How a box takes part in the flow of its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Static,
    /// In its place, and over the boxes that are static.
    Relative,
    /// Out of the flow.
    Absolute,
}

/// The style of a box. The pairs are of the horizontal axis and the vertical one, and the fours are sides or corners from
/// the top, or the top left, as a clock goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub text: TextStyle,
    pub display: Display,
    pub position: Position,
    pub inset: [Length; 4],
    pub size: [Length; 2],
    pub least: [Length; 2],
    pub most: [Length; 2],
    pub margin: [Length; 4],
    pub padding: [Length; 4],
    pub border: Border,
    pub radius: [Length; 4],
    pub hides_overflow: bool,
    pub opacity: f32,
    /// The axis on which the children follow each other: 0 is the horizontal one.
    pub axis: usize,
    pub is_reversed: bool,
    pub wrap: Wrap,
    pub grow: f32,
    pub shrink: f32,
    pub basis: Length,
    pub justify: Place,
    pub align: Place,
    pub align_self: Option<Place>,
    pub align_lines: Place,
    pub gap: [Length; 2],
    pub background: Color,
    pub gradients: Vec<Gradient>,
    pub fit: Fit,
}

impl Style {
    /// The style of a box without properties, whose text is as `text`.
    pub fn new(text: TextStyle) -> Self {
        Self {
            text,
            display: Display::Block,
            position: Position::Static,
            inset: [Length::Auto; 4],
            size: [Length::Auto; 2],
            least: [Length::Auto; 2],
            most: [Length::Auto; 2],
            margin: [Length::ZERO; 4],
            padding: [Length::ZERO; 4],
            border: Border { width: [MEDIUM; 4], is_solid: [false; 4], color: [None; 4] },
            radius: [Length::ZERO; 4],
            hides_overflow: false,
            opacity: 1.0,
            axis: 0,
            is_reversed: false,
            wrap: Wrap::One,
            grow: 0.0,
            shrink: 1.0,
            basis: Length::Auto,
            justify: Place::Start,
            align: Place::Stretch,
            align_self: None,
            align_lines: Place::Stretch,
            gap: [Length::ZERO; 2],
            background: Color::TRANSPARENT,
            gradients: Vec::new(),
            fit: Fit::Fill,
        }
    }

    /// The style that `properties` write for an element inside another with the text `outer`.
    pub fn read(properties: &[(String, String)], outer: &TextStyle) -> Result<Self, Error> {
        let mut style = Self::new(outer.inherited());
        style.text.read_first(properties)?;
        for (name, value) in properties {
            let value = value.trim();
            let read = match style.text.read(name, value) {
                Read::Unknown => match style.read_box(name, value) {
                    Read::Unknown => style.read_flex(name, value),
                    read => read,
                },
                read => read,
            };
            said(read, name, value)?;
        }
        Ok(style)
    }

    /// The way its children go in, with their margins: a box that is not flexible has them one under the other.
    pub fn is_flexible(&self) -> bool {
        self.display == Display::Flex
    }
}

/// The width of a border whose style is written without it.
const MEDIUM: f32 = 3.0;

fn said(read: Read, name: &str, value: &str) -> Result<(), Error> {
    match read {
        Read::Unknown => Err(Error::Property(name.to_owned())),
        Read::Wrong => Err(Error::Value { property: name.to_owned(), value: value.to_owned() }),
        Read::Done => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(properties: &[(&str, &str)]) -> Result<Style, Error> {
        let owned: Vec<(String, String)> =
            properties.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        Style::read(&owned, &TextStyle::default())
    }

    #[test]
    fn each_property_takes_its_values() {
        let style = read(&[
            ("border", "2px solid red"),
            ("border-bottom", "none"),
            ("color", "blue"),
            ("border-left-color", "currentColor"),
            ("flex", "2"),
            ("gap", "1em 5%"),
            ("font-size", "20px"),
            ("inset", "0 auto"),
            ("background", "linear-gradient(red, blue), #fff"),
        ])
        .unwrap();
        assert_eq!(style.border.widths().map(f32::to_bits), [2.0, 2.0, 0.0, 2.0].map(f32::to_bits));
        assert_eq!(style.border.color[3], Some(Color::from_rgba8(0, 0, 255, 255)));
        assert_eq!((style.grow, style.shrink, style.basis), (2.0, 1.0, Length::Percent(0.0)));
        assert_eq!(style.gap, [Length::Percent(5.0), Length::Px(20.0)]);
        assert_eq!(style.inset, [Length::ZERO, Length::Auto, Length::ZERO, Length::Auto]);
        assert_eq!((style.background, style.gradients.len()), (Color::WHITE, 1));
    }

    #[test]
    fn what_the_contract_does_not_have_is_an_error() {
        let property = |name: &str| Err(Error::Property(name.to_owned()));
        assert_eq!(read(&[("box-shadow", "none")]), property("box-shadow"));
        let wrong = [
            ("display", "grid"),
            ("width", "-1px"),
            ("padding", "auto"),
            ("opacity", "2"),
            ("flex-grow", "-1"),
            ("flex", "1 2 3 4"),
            ("flex-flow", "row row"),
            ("border", "1px dashed red"),
            ("border-radius", "1px / 2px"),
            ("background", "red, blue"),
            ("align-items", "baseline"),
            ("color", "reddish"),
            ("font-size", "large"),
            ("font-weight", "0"),
            ("line-height", "-1"),
            ("line-clamp", "0"),
            ("object-fit", "none"),
        ];
        for (name, value) in wrong {
            let error = Error::Value { property: name.to_owned(), value: value.to_owned() };
            assert_eq!(read(&[(name, value)]), Err(error), "{name}: {value}");
        }
    }
}
