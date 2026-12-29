//! The gradients of a background.

use rt_raster::skia::{Color, GradientStop, LinearGradient, Point, RadialGradient, Shader, SpreadMode, Transform};

use crate::number::{Length, angle, color, length, list, many};

/// A gradient over a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    shape: Shape,
    stops: Vec<Stop>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// Along a line at this angle, where zero goes up.
    Angle(f32),
    /// Towards a side or a corner: -1, 0 or 1 on each axis.
    Side([f32; 2]),
    /// From a centre to the farthest corner.
    Radial { is_circle: bool, center: [Length; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stop {
    color: Color,
    at: Option<Length>,
}

/// The gradient that `text` writes.
pub fn gradient(text: &str, current: Color, em: f32) -> Option<Gradient> {
    let (name, rest) = text.split_once('(')?;
    let parts = list(rest.strip_suffix(')')?, ',');
    let first = *parts.first()?;
    let shape = match name {
        "linear-gradient" => linear(first),
        "radial-gradient" => radial(first, em),
        _ => return None,
    };
    let colors = if shape.is_some() { &parts[1..] } else { &parts[..] };
    let default = if name == "linear-gradient" {
        Shape::Side([0.0, 1.0])
    } else {
        Shape::Radial { is_circle: false, center: [Length::Percent(50.0); 2] }
    };
    let stops: Vec<Vec<Stop>> = colors.iter().map(|stop| stops(stop, current, em)).collect::<Option<_>>()?;
    let stops = stops.concat();
    (stops.len() > 1).then_some(Gradient { shape: shape.unwrap_or(default), stops })
}

/// A colour with the places where it is, if it has any.
fn stops(text: &str, current: Color, em: f32) -> Option<Vec<Stop>> {
    let parts = list(text, ' ');
    let color = color(parts.first()?, current)?;
    if parts.len() > 3 {
        return None;
    }
    let places: Vec<Length> = parts[1..].iter().map(|place| length(place, em)).collect::<Option<_>>()?;
    if places.is_empty() {
        return Some(vec![Stop { color, at: None }]);
    }
    Some(places.into_iter().map(|at| Stop { color, at: Some(at) }).collect())
}

fn linear(text: &str) -> Option<Shape> {
    let Some(sides) = text.strip_prefix("to ") else { return angle(text).map(Shape::Angle) };
    let mut toward = [0.0, 0.0];
    for side in list(sides, ' ') {
        let (axis, way) = match side {
            "left" => (0, -1.0),
            "right" => (0, 1.0),
            "top" => (1, -1.0),
            "bottom" => (1, 1.0),
            _ => return None,
        };
        if toward[axis] != 0.0 {
            return None;
        }
        toward[axis] = way;
    }
    (toward != [0.0, 0.0]).then_some(Shape::Side(toward))
}

fn radial(text: &str, em: f32) -> Option<Shape> {
    let (shape, place) = text.split_once("at ").map_or((text, None), |(shape, place)| (shape, Some(place)));
    let is_circle = match shape.trim() {
        "circle" => true,
        "ellipse" => false,
        "" if place.is_some() => false,
        _ => return None,
    };
    let center = place.map_or(Some([Length::Percent(50.0); 2]), |place| position(place, em))?;
    Some(Shape::Radial { is_circle, center })
}

/// A place in a box: one or two lengths or names of sides, the horizontal one first.
fn position(text: &str, em: f32) -> Option<[Length; 2]> {
    let half = Length::Percent(50.0);
    let read = |part: &str, [start, end]: [&str; 2]| match part {
        "center" => Some(half),
        part if part == start => Some(Length::ZERO),
        part if part == end => Some(Length::Percent(100.0)),
        part => length(part, em),
    };
    let (across, down) = (["left", "right"], ["top", "bottom"]);
    match list(text, ' ')[..] {
        [one] => read(one, across).map(|x| [x, half]).or_else(|| read(one, down).map(|y| [half, y])),
        [x, y] => {
            let straight = read(x, across).zip(read(y, down));
            straight.or_else(|| read(y, across).zip(read(x, down))).map(|(x, y)| [x, y])
        }
        _ => None,
    }
}

impl Gradient {
    /// What fills the box at `origin` with `size`.
    pub fn shader(&self, origin: [f32; 2], size: [f32; 2]) -> Option<Shader<'static>> {
        let [x, y] = origin;
        let [width, height] = size;
        let toward = match self.shape {
            Shape::Radial { is_circle, center } => return self.radial(is_circle, center, origin, size),
            Shape::Angle(angle) => [angle.sin(), -angle.cos()],
            // The line of a corner makes the other two have the same colour.
            Shape::Side([across, down]) if across != 0.0 && down != 0.0 => {
                let far = width.hypot(height);
                [across * height / far, down * width / far]
            }
            Shape::Side(toward) => toward,
        };
        let long = (width * toward[0]).abs() + (height * toward[1]).abs();
        let center = Point::from_xy(x + width / 2.0, y + height / 2.0);
        let half = [toward[0] * long / 2.0, toward[1] * long / 2.0];
        let start = Point::from_xy(center.x - half[0], center.y - half[1]);
        let end = Point::from_xy(center.x + half[0], center.y + half[1]);
        let (from, to, stops) = self.span(long);
        let at = |part: f32| Point::from_xy(start.x + (end.x - start.x) * part, start.y + (end.y - start.y) * part);
        LinearGradient::new(at(from), at(to), stops, SpreadMode::Pad, Transform::identity())
    }

    fn radial(
        &self,
        is_circle: bool,
        center: [Length; 2],
        origin: [f32; 2],
        size: [f32; 2],
    ) -> Option<Shader<'static>> {
        let place = [0, 1].map(|axis| center[axis].or_zero(Some(size[axis])));
        let far = [0, 1].map(|axis| place[axis].abs().max((size[axis] - place[axis]).abs()));
        // The ellipse to the farthest corner has the proportions of the one to the farthest side.
        let radius =
            if is_circle { [far[0].hypot(far[1]); 2] } else { far.map(|side| side * std::f32::consts::SQRT_2) };
        let (from, to, stops) = self.span(radius[0]);
        let center = Point::from_xy(origin[0] + place[0], origin[1] + place[1]);
        let flat = Transform::from_translate(center.x, center.y)
            .pre_scale(1.0, radius[1] / radius[0])
            .pre_translate(-center.x, -center.y);
        let [start, end] = [from, to].map(|part| (radius[0] * part).max(0.0));
        RadialGradient::new(center, start, center, end, stops, SpreadMode::Pad, flat)
    }

    /// The parts of a line `long` pixels long where the first and the last colour are, with the colours between them.
    fn span(&self, long: f32) -> (f32, f32, Vec<GradientStop>) {
        let mut places: Vec<Option<f32>> = self
            .stops
            .iter()
            .map(|stop| stop.at.and_then(|at| at.of(Some(long))).map(|at| if long > 0.0 { at / long } else { 0.0 }))
            .collect();
        let last = places.len() - 1;
        places[0] = places[0].or(Some(0.0));
        places[last] = places[last].or(Some(1.0));
        let places = between(&places);
        let (from, to) = (places[0], places[last]);
        let wide = if to > from { to - from } else { 1.0 };
        let stop = |(place, stop): (&f32, &Stop)| GradientStop::new((place - from) / wide, stop.color);
        (from, from + wide, places.iter().zip(&self.stops).map(stop).collect())
    }
}

/// `places` in order, with those that are not said at the same distance between the others.
fn between(places: &[Option<f32>]) -> Vec<f32> {
    let mut found: Vec<f32> = Vec::with_capacity(places.len());
    for place in places {
        if let Some(place) = place {
            let least = found.last().copied().unwrap_or(f32::NEG_INFINITY);
            found.push(place.max(least));
            continue;
        }
        let rest = &places[found.len()..];
        let missing = rest.iter().take_while(|place| place.is_none()).count();
        let last = found.last().copied().unwrap_or(0.0);
        let next = rest.get(missing).copied().flatten().unwrap_or(1.0).max(last);
        found.push(last + (next - last) / many(missing + 1));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<Gradient> {
        gradient(text, Color::BLACK, 16.0)
    }

    #[test]
    fn the_forms_of_a_gradient() {
        assert_eq!(read("linear-gradient(red, blue)"), read("linear-gradient(to bottom, red, blue)"));
        assert_eq!(read("radial-gradient(red, blue)"), read("radial-gradient(ellipse at center, red, blue)"));
        assert_eq!(read("radial-gradient(at top left, red, blue)"), read("radial-gradient(at 0 0, red, blue)"));
        assert_eq!(read("linear-gradient(red 1px 2px, blue)").map(|made| made.stops.len()), Some(3));
        let wrong = [
            "linear-gradient(red)",
            "linear-gradient(to left right, red, blue)",
            "linear-gradient(to, red, blue)",
            "conic-gradient(red, blue)",
            "linear-gradient(red, 20%, blue)",
            "radial-gradient(square, red, blue)",
            "linear-gradient(red, blue",
            "red",
        ];
        for text in wrong {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn the_places_that_are_not_said_are_between_the_others() {
        assert_eq!(between(&[Some(0.0), None, None, None, Some(1.0)]), [0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(between(&[Some(0.5), Some(0.2), Some(1.0)]), [0.5, 0.5, 1.0]);
    }
}
