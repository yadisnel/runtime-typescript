//! The properties of boxes, borders, backgrounds and flexible boxes.

use rt_raster::skia::Color;

use super::{Display, Fit, Place, Read, Style, Wrap, set, word};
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

fn is_a_distribution(place: Place) -> bool {
    matches!(place, Place::Between | Place::Around | Place::Evenly)
}

fn is_at_least_zero(length: &Length) -> bool {
    !matches!(length, Length::Px(number) | Length::Percent(number) if *number < 0.0)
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
        length(value, self.text.size).filter(is_at_least_zero)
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
                set(&mut self.display, word(value, &words))
            }
            "position" => {
                self.is_positioned = true;
                set(&mut self.is_absolute, word(value, &[("relative", false), ("absolute", true)]))
            }
            "inset" => set(&mut self.inset, sides(value, |side| self.auto(side))),
            "top" | "right" | "bottom" | "left" => {
                let side = which(name, "", SIDES, "").unwrap_or(0);
                set(&mut self.inset[side], self.auto(value))
            }
            "width" | "height" => set(&mut self.size[axis], self.side(value, "auto")),
            "min-width" | "min-height" => set(&mut self.least[axis], self.side(value, "auto")),
            "max-width" | "max-height" => set(&mut self.most[axis], self.side(value, "none")),
            "margin" => set(&mut self.margin, sides(value, |side| self.auto(side))),
            "padding" => set(&mut self.padding, sides(value, |side| self.extent(side))),
            "overflow" => set(&mut self.hides_overflow, word(value, &[("visible", false), ("hidden", true)])),
            "opacity" => set(&mut self.opacity, number(value).filter(|part| (0.0..=1.0).contains(part))),
            "object-fit" => {
                let words = [("fill", Fit::Fill), ("contain", Fit::Contain), ("cover", Fit::Cover)];
                set(&mut self.fit, word(value, &words))
            }
            _ => self.read_side(name, value),
        }
    }

    fn read_side(&mut self, name: &str, value: &str) -> Read {
        if let Some(side) = which(name, "margin-", SIDES, "") {
            return set(&mut self.margin[side], self.auto(value));
        }
        if let Some(side) = which(name, "padding-", SIDES, "") {
            return set(&mut self.padding[side], self.extent(value));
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
            "border-width" => return set(&mut self.border.width, sides(value, width)),
            "border-style" => return set(&mut self.border.is_solid, sides(value, |text| word(text, &SOLID))),
            "border-color" => return set(&mut self.border.color, sides(value, paint)),
            "border-radius" => return set(&mut self.radius, sides(value, |corner| self.extent(corner))),
            _ => {}
        }
        if let Some(corner) = which(name, "border-", CORNERS, "-radius") {
            return set(&mut self.radius[corner], self.extent(value));
        }
        if let Some(side) = which(name, "border-", SIDES, "-width") {
            return set(&mut self.border.width[side], width(value));
        }
        if let Some(side) = which(name, "border-", SIDES, "-style") {
            return set(&mut self.border.is_solid[side], word(value, &SOLID));
        }
        if let Some(side) = which(name, "border-", SIDES, "-color") {
            return set(&mut self.border.color[side], paint(value));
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
            "background-color" => set(&mut self.background, color(value, current)),
            "background-image" if value == "none" => set(&mut self.gradients, Some(Vec::new())),
            "background-image" => {
                let layers = list(value, ',').into_iter().map(|layer| gradient(layer, current, em));
                set(&mut self.gradients, layers.collect())
            }
            "background" => {
                let mut layers = list(value, ',');
                let last = layers.last().and_then(|last| color(last, current));
                if last.is_some() || value == "none" {
                    layers.pop();
                }
                let gradients: Option<Vec<_>> = layers.into_iter().map(|layer| gradient(layer, current, em)).collect();
                self.background = last.unwrap_or(Color::TRANSPARENT);
                set(&mut self.gradients, gradients)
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
            "flex-wrap" => set(&mut self.wrap, word(value, &WRAPS)),
            "flex-flow" => self.read_flow(value),
            "flex-grow" => set(&mut self.grow, factor),
            "flex-shrink" => set(&mut self.shrink, factor),
            "flex-basis" => set(&mut self.basis, self.side(value, "auto")),
            "flex" => self.read_factors(value),
            "justify-content" => set(&mut self.justify, place.filter(|place| *place != Place::Stretch)),
            "align-items" => set(&mut self.align, one(place)),
            "align-self" if value == "auto" => set(&mut self.align_self, Some(None)),
            "align-self" => set(&mut self.align_self, one(place).map(Some)),
            "align-content" => set(&mut self.align_lines, place),
            "row-gap" => set(&mut self.gap[1], self.extent(value)),
            "column-gap" => set(&mut self.gap[0], self.extent(value)),
            "gap" => {
                let read: Option<Vec<Length>> = list(value, ' ').into_iter().map(|gap| self.extent(gap)).collect();
                let gaps = match read.as_deref() {
                    Some([both]) => Some([*both; 2]),
                    Some([rows, columns]) => Some([*columns, *rows]),
                    _ => None,
                };
                set(&mut self.gap, gaps)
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
