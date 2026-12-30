//! The properties of boxes, borders, backgrounds and flexible boxes.

use rt_raster::skia::Color;

use super::{Display, Fit, Place, Position, Read, Style, Wrap, set, word};
use crate::gradient::gradient;
use crate::number::{Length, color, length, list, number, pixels, sides};

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-right", "bottom-left"];
const SOLID: [(&str, bool); 2] = [("solid", true), ("none", false)];
const DIRECTIONS: [(&str, (usize, bool)); 4] =
    [("row", (0, false)), ("row-reverse", (0, true)), ("column", (1, false)), ("column-reverse", (1, true))];
const WRAPS: [(&str, Wrap); 3] = [("nowrap", Wrap::One), ("wrap", Wrap::Many), ("wrap-reverse", Wrap::Reverse)];
const PLACES: [(&str, Place); 9] = [
    ("flex-start", Place::Start),
    ("flex-end", Place::End),
    ("start", Place::TextStart),
    ("end", Place::TextEnd),
    ("center", Place::Center),
    ("space-between", Place::Between),
    ("space-around", Place::Around),
    ("space-evenly", Place::Evenly),
    ("stretch", Place::Stretch),
];

const POSITIONS: [(&str, Position); 2] = [("relative", Position::Relative), ("absolute", Position::Absolute)];

fn is_a_distribution(place: Place) -> bool {
    matches!(place, Place::Between | Place::Around | Place::Evenly)
}

fn is_at_least_zero(length: Length) -> bool {
    !matches!(length, Length::Px(number) | Length::Percent(number) if number < 0.0)
}

/// Which of `names` is in the place of `prefix`, then the name, then `suffix`.
fn which(name: &str, prefix: &str, names: [&str; 4], suffix: &str) -> Option<usize> {
    let name = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    names.iter().position(|side| *side == name)
}

impl Style {
    /// A length or `auto`.
    fn auto(&self, value: &str) -> Option<Length> {
        if value == "auto" { Some(Length::Auto) } else { length(value, self.text.size) }
    }

    /// A length from zero.
    fn extent(&self, value: &str) -> Option<Length> {
        length(value, self.text.size).filter(|value| is_at_least_zero(*value))
    }

    /// A width or a height, where `none` is as good as `auto`.
    fn side(&self, value: &str, nothing: &str) -> Option<Length> {
        if value == nothing { Some(Length::Auto) } else { self.extent(value) }
    }

    pub(super) fn read_box(&mut self, name: &str, value: &str) -> Read {
        let axis = usize::from(name.ends_with("height"));
        match name {
            "display" => {
                let words = [("block", Display::Block), ("flex", Display::Flex), ("none", Display::None)];
                set(word(value, &words), &mut self.display)
            }
            "position" => set(word(value, &POSITIONS), &mut self.position),
            "inset" => set(sides(value, |side| self.auto(side)), &mut self.inset),
            "top" | "right" | "bottom" | "left" => {
                let side = which(name, "", SIDES, "").unwrap_or(0);
                set(self.auto(value), &mut self.inset[side])
            }
            "width" | "height" => set(self.side(value, "auto"), &mut self.size[axis]),
            "min-width" | "min-height" => set(self.side(value, "auto"), &mut self.least[axis]),
            "max-width" | "max-height" => set(self.side(value, "none"), &mut self.most[axis]),
            "margin" => set(sides(value, |side| self.auto(side)), &mut self.margin),
            "padding" => set(sides(value, |side| self.extent(side)), &mut self.padding),
            "overflow" => set(word(value, &[("visible", false), ("hidden", true)]), &mut self.hides_overflow),
            "opacity" => set(number(value).filter(|part| (0.0..=1.0).contains(part)), &mut self.opacity),
            "object-fit" => {
                let words = [("fill", Fit::Fill), ("contain", Fit::Contain), ("cover", Fit::Cover)];
                set(word(value, &words), &mut self.fit)
            }
            _ => self.read_side(name, value),
        }
    }

    fn read_side(&mut self, name: &str, value: &str) -> Read {
        if let Some(side) = which(name, "margin-", SIDES, "") {
            return set(self.auto(value), &mut self.margin[side]);
        }
        if let Some(side) = which(name, "padding-", SIDES, "") {
            return set(self.extent(value), &mut self.padding[side]);
        }
        if name.starts_with("background") { self.read_background(name, value) } else { self.read_border(name, value) }
    }

    fn read_border(&mut self, name: &str, value: &str) -> Read {
        let current = self.text.color;
        let width = |text: &str| pixels(text, self.text.size).filter(|width| *width >= 0.0);
        let paint = |text: &str| color(text, current).map(Some);
        let all = [0, 1, 2, 3];
        match name {
            "border" => return self.edge(&all, value),
            "border-width" => return set(sides(value, width), &mut self.border.width),
            "border-style" => return set(sides(value, |text| word(text, &SOLID)), &mut self.border.is_solid),
            "border-color" => return set(sides(value, paint), &mut self.border.color),
            "border-radius" => return set(sides(value, |corner| self.extent(corner)), &mut self.radius),
            _ => {}
        }
        if let Some(corner) = which(name, "border-", CORNERS, "-radius") {
            return set(self.extent(value), &mut self.radius[corner]);
        }
        if let Some(side) = which(name, "border-", SIDES, "-width") {
            return set(width(value), &mut self.border.width[side]);
        }
        if let Some(side) = which(name, "border-", SIDES, "-style") {
            return set(word(value, &SOLID), &mut self.border.is_solid[side]);
        }
        if let Some(side) = which(name, "border-", SIDES, "-color") {
            return set(paint(value), &mut self.border.color[side]);
        }
        which(name, "border-", SIDES, "").map_or(Read::Unknown, |side| self.edge(&[side], value))
    }

    /// The width, the style and the colour of the border at `edges`, in any order. What is not said is as at the start.
    fn edge(&mut self, edges: &[usize], value: &str) -> Read {
        let start = Self::new(self.text.clone()).border;
        let (mut wide, mut solid, mut paint) = (None, None, None);
        for part in list(value, ' ') {
            if let Some(width) = pixels(part, self.text.size).filter(|width| *width >= 0.0 && wide.is_none()) {
                wide = Some(width);
            } else if let Some(style) = word(part, &SOLID).filter(|_| solid.is_none()) {
                solid = Some(style);
            } else if let Some(color) = color(part, self.text.color).filter(|_| paint.is_none()) {
                paint = Some(color);
            } else {
                return Read::Wrong;
            }
        }
        for side in edges {
            self.border.width[*side] = wide.unwrap_or(start.width[*side]);
            self.border.is_solid[*side] = solid.unwrap_or(false);
            self.border.color[*side] = paint;
        }
        Read::Done
    }

    fn read_background(&mut self, name: &str, value: &str) -> Read {
        let (current, em) = (self.text.color, self.text.size);
        match name {
            "background-color" => set(color(value, current), &mut self.background),
            "background-image" if value == "none" => set(Some(Vec::new()), &mut self.gradients),
            "background-image" => {
                let layers = list(value, ',').into_iter().map(|layer| gradient(layer, current, em));
                set(layers.collect(), &mut self.gradients)
            }
            "background" => {
                let mut layers = list(value, ',');
                let last = layers.last().and_then(|last| color(last, current));
                if last.is_some() || value == "none" {
                    layers.pop();
                }
                let gradients: Option<Vec<_>> = layers.into_iter().map(|layer| gradient(layer, current, em)).collect();
                self.background = last.unwrap_or(Color::TRANSPARENT);
                set(gradients, &mut self.gradients)
            }
            _ => Read::Unknown,
        }
    }

    pub(super) fn read_flex(&mut self, name: &str, value: &str) -> Read {
        let place = word(value, &PLACES);
        let one = |found: Option<Place>| found.filter(|place| !is_a_distribution(*place));
        let factor = number(value).filter(|factor| *factor >= 0.0);
        match name {
            "flex-direction" => self.read_direction(word(value, &DIRECTIONS)),
            "flex-wrap" => set(word(value, &WRAPS), &mut self.wrap),
            "flex-flow" => self.read_flow(value),
            "flex-grow" => set(factor, &mut self.grow),
            "flex-shrink" => set(factor, &mut self.shrink),
            "flex-basis" => set(self.side(value, "auto"), &mut self.basis),
            "flex" => self.read_factors(value),
            "justify-content" => set(place.filter(|place| *place != Place::Stretch), &mut self.justify),
            "align-items" => set(one(place), &mut self.align),
            "align-self" if value == "auto" => set(Some(None), &mut self.align_self),
            "align-self" => set(one(place).map(Some), &mut self.align_self),
            "align-content" => set(place, &mut self.align_lines),
            "row-gap" => set(self.extent(value), &mut self.gap[1]),
            "column-gap" => set(self.extent(value), &mut self.gap[0]),
            "gap" => {
                let read: Option<Vec<Length>> = list(value, ' ').into_iter().map(|gap| self.extent(gap)).collect();
                let gaps = match read.as_deref() {
                    Some([both]) => Some([*both; 2]),
                    Some([rows, columns]) => Some([*columns, *rows]),
                    _ => None,
                };
                set(gaps, &mut self.gap)
            }
            _ => Read::Unknown,
        }
    }

    fn read_direction(&mut self, direction: Option<(usize, bool)>) -> Read {
        let Some((axis, is_reversed)) = direction else { return Read::Wrong };
        (self.axis, self.is_reversed) = (axis, is_reversed);
        Read::Done
    }

    fn read_flow(&mut self, value: &str) -> Read {
        let parts = list(value, ' ');
        let direction = parts.iter().find_map(|part| word(part, &DIRECTIONS));
        let wrap = parts.iter().find_map(|part| word(part, &WRAPS));
        let found = usize::from(direction.is_some()) + usize::from(wrap.is_some());
        if parts.is_empty() || found != parts.len() {
            return Read::Wrong;
        }
        self.wrap = wrap.unwrap_or(Wrap::One);
        self.read_direction(direction.or(Some((0, false))))
    }

    /// `flex`: how much the box grows, how much it shrinks and the size from which it does.
    fn read_factors(&mut self, value: &str) -> Read {
        let factor = |text: &str| number(text).filter(|factor| *factor >= 0.0);
        let read = match list(value, ' ')[..] {
            ["none"] => Some((0.0, 0.0, Length::Auto)),
            ["auto"] => Some((1.0, 1.0, Length::Auto)),
            [one] => match factor(one) {
                Some(grow) => Some((grow, 1.0, Length::Percent(0.0))),
                None => self.side(one, "auto").map(|basis| (1.0, 1.0, basis)),
            },
            [grow, two] => factor(grow).and_then(|grow| match factor(two) {
                Some(shrink) => Some((grow, shrink, Length::Percent(0.0))),
                None => self.side(two, "auto").map(|basis| (grow, 1.0, basis)),
            }),
            [grow, shrink, basis] => {
                factor(grow).zip(factor(shrink)).zip(self.side(basis, "auto")).map(|((g, s), basis)| (g, s, basis))
            }
            _ => None,
        };
        let Some((grow, shrink, basis)) = read else { return Read::Wrong };
        (self.grow, self.shrink, self.basis) = (grow, shrink, basis);
        Read::Done
    }
}
