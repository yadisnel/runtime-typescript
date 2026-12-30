//! The numbers of the styles: lengths, lists of values and colours.

use std::str::FromStr as _;

use rt_raster::skia::Color;
use rt_raster::svg::svgtypes;

/// The size of the text of a page, which `rem` multiplies.
const REM: f32 = 16.0;

/// A length of a style.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// What the content or the rest of the style says.
    #[default]
    Auto,
    /// Pixels.
    Px(f32),
    /// Hundredths of something of the parent.
    Percent(f32),
}

impl Length {
    pub const ZERO: Self = Self::Px(0.0);

    /// The pixels, where the hundredths are of `whole`.
    pub fn of(self, whole: Option<f32>) -> Option<f32> {
        match self {
            Self::Auto => None,
            Self::Px(pixels) => Some(pixels),
            Self::Percent(part) => whole.map(|whole| whole * part / 100.0),
        }
    }

    /// The pixels, where `auto` is zero.
    pub fn or_zero(self, whole: Option<f32>) -> f32 {
        self.of(whole).unwrap_or(0.0)
    }
}

/// `count` as a number of pixels. An image has no side of more than [`crate::MOST_PIXELS`], which `f32` has exactly.
pub fn whole(count: u32) -> f32 {
    let [low, high] = [count & 0xffff, count >> 16].map(|half| u16::try_from(half).unwrap_or(u16::MAX));
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// How many there are, as a number to multiply with.
pub fn many(count: usize) -> f32 {
    whole(u32::try_from(count).unwrap_or(u32::MAX))
}

/// A finite number.
pub fn number(text: &str) -> Option<f32> {
    let is_plain = text.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.'));
    text.parse().ok().filter(|number: &f32| is_plain && number.is_finite())
}

/// A number and its unit.
fn parts(text: &str) -> Option<(f32, &str)> {
    let end = text.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(text.len());
    Some((number(&text[..end])?, &text[end..]))
}

/// A length, where `em` is the size of the text.
pub fn length(text: &str, em: f32) -> Option<Length> {
    let (number, unit) = parts(text)?;
    match unit {
        "" | "px" => Some(Length::Px(number)),
        "em" => Some(Length::Px(number * em)),
        "rem" => Some(Length::Px(number * REM)),
        "%" => Some(Length::Percent(number)),
        _ => None,
    }
}

/// A length that is not a part of anything.
pub fn pixels(text: &str, em: f32) -> Option<f32> {
    length(text, em)?.of(None)
}

/// An angle in radians.
pub fn angle(text: &str) -> Option<f32> {
    let (number, unit) = parts(text)?;
    match unit {
        "deg" => Some(number.to_radians()),
        "grad" => Some((number * 0.9).to_radians()),
        "rad" => Some(number),
        "turn" => Some((number * 360.0).to_radians()),
        _ => None,
    }
}

/// The values of `text` at `separator`, or at the white space when it is a space, except inside brackets.
pub fn list(text: &str, separator: char) -> Vec<&str> {
    let (mut depth, mut start, mut found) = (0_u32, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && (c == separator || separator == ' ' && c.is_whitespace()) {
            found.push(text[start..at].trim());
            start = at + c.len_utf8();
        }
    }
    found.push(text[start..].trim());
    if separator == ' ' {
        found.retain(|part| !part.is_empty());
    }
    found
}

/// The four values, from the top as a clock goes, that one to four give.
pub fn sides<T: Copy>(text: &str, read: impl Fn(&str) -> Option<T>) -> Option<[T; 4]> {
    let values: Vec<T> = list(text, ' ').into_iter().map(read).collect::<Option<_>>()?;
    match values[..] {
        [all] => Some([all; 4]),
        [vertical, horizontal] => Some([vertical, horizontal, vertical, horizontal]),
        [top, horizontal, bottom] => Some([top, horizontal, bottom, horizontal]),
        [top, right, bottom, left] => Some([top, right, bottom, left]),
        _ => None,
    }
}

/// A colour, where `currentcolor` is `current`.
pub fn color(text: &str, current: Color) -> Option<Color> {
    if text.eq_ignore_ascii_case("currentcolor") {
        return Some(current);
    }
    if text.eq_ignore_ascii_case("transparent") {
        return Some(Color::TRANSPARENT);
    }
    let svgtypes::Color { red, green, blue, alpha } = svgtypes::Color::from_str(text).ok()?;
    Some(Color::from_rgba8(red, green, blue, alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_have_the_units_of_the_contract() {
        let read = |text| length(text, 20.0);
        assert_eq!(read("12"), Some(Length::Px(12.0)));
        assert_eq!(read("-1.5px"), Some(Length::Px(-1.5)));
        assert_eq!(read("2em"), Some(Length::Px(40.0)));
        assert_eq!(read("2rem"), Some(Length::Px(32.0)));
        assert_eq!(read("50%").and_then(|half| half.of(Some(30.0))), Some(15.0));
        assert_eq!(read("50%").and_then(|half| half.of(None)), None);
        for wrong in ["", "px", "1vw", "1 px", "inf", "1e3", "1..2"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert_eq!(pixels("5%", 1.0), None);
    }

    #[test]
    fn angles_and_lists() {
        assert_eq!(angle("180deg"), angle("0.5turn"));
        assert_eq!(angle("200grad"), angle("180deg"));
        assert_eq!(angle("2rad"), Some(2.0));
        assert_eq!(angle("2"), None);
        assert_eq!(list("rgb(1, 2, 3) 10%, red", ','), ["rgb(1, 2, 3) 10%", "red"]);
        assert_eq!(list("1px  solid\trgb(1, 2, 3)", ' '), ["1px", "solid", "rgb(1, 2, 3)"]);
        assert_eq!(sides("1 2 3", number), Some([1.0, 2.0, 3.0, 2.0]));
        assert_eq!(sides("1 2 3 4 5", number), None);
        assert_eq!(sides("", number), None);
    }

    #[test]
    fn colours_and_counts() {
        assert_eq!(color("transparent", Color::BLACK), Some(Color::TRANSPARENT));
        assert_eq!(color("CurrentColor", Color::WHITE), Some(Color::WHITE));
        assert_eq!(color("#ff000080", Color::BLACK), Some(Color::from_rgba8(255, 0, 0, 128)));
        assert_eq!(color("reddish", Color::BLACK), None);
        assert!((whole(70_000) - 70_000.0).abs() < f32::EPSILON);
    }
}
