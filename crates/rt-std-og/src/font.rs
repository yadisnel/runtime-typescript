//! The fonts of an image: the one of each character, its measures and its glyphs.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rt_raster::shape::{Direction, Face, Feature, Script, UnicodeBuffer, Variation, shape};
use rt_raster::ttf::Tag;

use crate::error::Error;
use crate::style::TextStyle;

const WEIGHT: Tag = Tag::from_bytes(b"wght");
/// The ligatures, which letters with space between them do not make.
const LIGATURES: [Tag; 2] = [Tag::from_bytes(b"liga"), Tag::from_bytes(b"clig")];

/// A font for the text of an image.
#[derive(Clone, Copy, Debug)]
pub struct Font<'a> {
    /// The name that `font-family` writes.
    pub family: &'a str,
    /// The weight, from 1 to 1000. A variable font has those of its axis.
    pub weight: u16,
    /// Whether its letters are italic.
    pub is_italic: bool,
    /// The file, in TrueType or OpenType.
    pub data: &'a [u8],
}

struct Loaded<'a> {
    family: String,
    /// The least weight and the greatest one.
    weights: [f32; 2],
    is_italic: bool,
    is_variable: bool,
    face: Face<'a>,
}

/// The fonts, ready to give glyphs.
pub struct Fonts<'a> {
    loaded: Vec<Loaded<'a>>,
    /// The faces of the variable fonts, by the place of the font and the bits of the weight.
    varied: RefCell<BTreeMap<(usize, u32), Rc<Face<'a>>>>,
}

/// A glyph and where it goes, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub id: u16,
    /// The place of its first character in the text.
    pub at: usize,
    pub advance: f32,
    /// How far from its place it is drawn: to the right and up.
    pub offset: [f32; 2],
}

/// How far from the line that text stands on it goes up and down, and the space between two lines.
#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub up: f32,
    pub down: f32,
    pub gap: f32,
}

/// `units` of a font, none of which has more than 16 bits in its files.
fn units(units: i32) -> f32 {
    f32::from(i16::try_from(units).unwrap_or(if units < 0 { i16::MIN } else { i16::MAX }))
}

impl<'a> Fonts<'a> {
    pub fn new(fonts: &[Font<'a>]) -> Result<Self, Error> {
        let load = |font: &Font<'a>| {
            let face = Face::from_slice(font.data, 0).ok_or_else(|| Error::Font(font.family.to_owned()))?;
            let axis = face.variation_axes().into_iter().find(|axis| axis.tag == WEIGHT);
            let weight = f32::from(font.weight);
            Ok(Loaded {
                family: font.family.to_lowercase(),
                weights: axis.map_or([weight; 2], |axis| [axis.min_value, axis.max_value]),
                is_italic: font.is_italic,
                is_variable: axis.is_some(),
                face,
            })
        };
        let loaded = fonts.iter().map(load).collect::<Result<_, _>>()?;
        Ok(Self { loaded, varied: RefCell::default() })
    }

    /// The fonts in the order in which text of `style` asks them for its characters.
    pub fn order(&self, style: &TextStyle) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.loaded.len()).collect();
        let family = |font: &Loaded<'_>| {
            style.families.iter().position(|family| *family == font.family).unwrap_or(style.families.len())
        };
        order.sort_by(|a, b| {
            let [a, b] = [a, b].map(|at| &self.loaded[*at]);
            let italic = (a.is_italic != style.is_italic).cmp(&(b.is_italic != style.is_italic));
            let far = distance(a.weights, style.weight).total_cmp(&distance(b.weights, style.weight));
            family(a).cmp(&family(b)).then(italic).then(far)
        });
        order
    }

    /// The first font of `order` that has `c`.
    pub fn with(&self, order: &[usize], c: char) -> Option<usize> {
        order.iter().copied().find(|at| self.loaded[*at].face.glyph_index(c).is_some())
    }

    /// The font in the place `at` with the weight of `style`.
    pub fn face(&self, at: usize, style: &TextStyle) -> Rc<Face<'a>> {
        let font = &self.loaded[at];
        let weight = if font.is_variable { style.weight.clamp(font.weights[0], font.weights[1]) } else { 0.0 };
        let make = || {
            let mut face = font.face.clone();
            if font.is_variable {
                face.set_variations(&[Variation { tag: WEIGHT, value: weight }]);
            }
            Rc::new(face)
        };
        Rc::clone(self.varied.borrow_mut().entry((at, weight.to_bits())).or_insert_with(make))
    }

    /// The measures of the font in the place `at` for text of `style`, in whole pixels as browsers have them.
    pub fn metrics(&self, at: usize, style: &TextStyle) -> Metrics {
        let face = self.face(at, style);
        let scale = scale(&face, style);
        Metrics {
            up: (f32::from(face.ascender()) * scale).round(),
            down: (-f32::from(face.descender()) * scale).round(),
            gap: (f32::from(face.line_gap()).max(0.0) * scale).round(),
        }
    }

    /// The glyphs of the part of `text` that `part` is, from left to right. All of it is of `style`, of the script
    /// `script` and in the font in the place `at`.
    pub fn glyphs(
        &self,
        (text, part): (&str, std::ops::Range<usize>),
        (at, style): (usize, &TextStyle),
        (script, is_right_to_left): ([u8; 4], bool),
    ) -> Vec<Glyph> {
        let face = self.face(at, style);
        let scale = scale(&face, style);
        let mut buffer = UnicodeBuffer::new();
        buffer.set_pre_context(&text[..part.start]);
        buffer.push_str(&text[part.clone()]);
        buffer.set_post_context(&text[part.end..]);
        buffer.set_direction(if is_right_to_left { Direction::RightToLeft } else { Direction::LeftToRight });
        if let Some(script) = Script::from_iso15924_tag(Tag::from_bytes(&script)) {
            buffer.set_script(script);
        }
        let spaced = style.letter_spacing != 0.0;
        let features = LIGATURES.map(|tag| Feature::new(tag, 0, ..));
        let shaped = shape(&face, if spaced { &features } else { &[] }, buffer);
        let found = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
        let mut glyphs: Vec<Glyph> = found
            .map(|(info, place)| Glyph {
                id: u16::try_from(info.glyph_id).unwrap_or(0),
                at: part.start + usize::try_from(info.cluster).unwrap_or(0),
                advance: units(place.x_advance) * scale,
                offset: [units(place.x_offset) * scale, units(place.y_offset) * scale],
            })
            .collect();
        // The space goes after all the glyphs of a character.
        for n in 0..glyphs.len() {
            if glyphs.get(n + 1).is_none_or(|next| next.at != glyphs[n].at) {
                glyphs[n].advance += style.letter_spacing;
            }
        }
        glyphs
    }
}

/// The pixels of each unit of `face` in text of `style`.
pub fn scale(face: &Face<'_>, style: &TextStyle) -> f32 {
    style.size / units(face.units_per_em())
}

/// How far a font with the weights from `least` to `most` is from `wanted`, by the order of CSS: a bold text takes the
/// bolder fonts before, a light one the lighter ones, and a normal one those up to 500.
fn distance([least, most]: [f32; 2], wanted: f32) -> f32 {
    /// More than between any two weights.
    const AFTER: f32 = 1000.0;
    if (least..=most).contains(&wanted) {
        return 0.0;
    }
    let is_bolder = least > wanted;
    let far = if is_bolder { least - wanted } else { wanted - most };
    match wanted {
        wanted if wanted > 500.0 => far + if is_bolder { 0.0 } else { AFTER },
        wanted if wanted < 400.0 => far + if is_bolder { AFTER } else { 0.0 },
        _ if is_bolder && least <= 500.0 => far,
        _ => far + if is_bolder { 2.0 * AFTER } else { AFTER },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nearest(wanted: f32, weights: &[f32]) -> f32 {
        let far = |weight: &&f32| distance([**weight; 2], wanted);
        *weights.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
    }

    #[test]
    fn the_nearest_weight_is_that_of_css() {
        let cases: [(f32, &[f32], f32); 6] = [
            (400.0, &[300.0, 500.0, 700.0], 500.0),
            (400.0, &[300.0, 600.0], 300.0),
            (500.0, &[400.0, 600.0], 400.0),
            (600.0, &[500.0, 900.0], 900.0),
            (300.0, &[100.0, 400.0], 100.0),
            (700.0, &[400.0, 600.0], 600.0),
        ];
        for (wanted, weights, expected) in cases {
            assert!((nearest(wanted, weights) - expected).abs() < f32::EPSILON, "{wanted} of {weights:?}");
        }
        assert!(distance([100.0, 900.0], 650.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_file_that_is_not_a_font_is_an_error() {
        let font = Font { family: "Broken", weight: 400, is_italic: false, data: b"nothing" };
        assert_eq!(Fonts::new(&[font]).err(), Some(Error::Font("Broken".to_owned())));
    }
}
