//! The outline of a box: a rectangle with round corners.

use rt_raster::path::{Path, PathBuilder};

use crate::number::Length;
use crate::style::Style;

/// How far the two inner points of a cubic curve that is a quarter of a circle are from its ends, by its radius.
const QUARTER: f32 = 0.552_284_8;

/// A rectangle with round corners.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    /// The left, the top, the right and the bottom.
    pub sides: [f32; 4],
    /// The horizontal radius and the vertical one of each corner, from the top left as a clock goes.
    radii: [[f32; 2]; 4],
}

impl Round {
    /// The place of a box, with its corners.
    pub fn new(style: &Style, [x, y, width, height]: [f32; 4]) -> Self {
        let sides = [x.round(), y.round(), (x + width).round(), (y + height).round()];
        let size = [sides[2] - sides[0], sides[3] - sides[1]];
        let radius = |corner: Length| size.map(|side| corner.or_zero(Some(side)));
        let radii = style.radius.map(radius);
        // Two corners that do not fit in a side are smaller, and all of them in the same proportion.
        let pairs = [(0, 1, 0), (1, 2, 1), (2, 3, 0), (3, 0, 1)];
        let fits = pairs.map(|(a, b, axis): (usize, usize, usize)| {
            let sum = radii[a][axis] + radii[b][axis];
            if sum > size[axis] { size[axis] / sum } else { 1.0 }
        });
        let part = fits.into_iter().fold(1.0, f32::min);
        Self { sides, radii: radii.map(|radius| radius.map(|side| side * part)) }
    }

    /// What is left without `edges`, the width of each side.
    pub fn smaller(&self, edges: [f32; 4]) -> Self {
        let [left, top, right, bottom] = self.sides;
        let [up, after, down, before] = edges;
        let sides = [left + before, top + up, (right - after).max(left + before), (bottom - down).max(top + up)];
        let around = [[before, up], [after, up], [after, down], [before, down]];
        let mut radii = self.radii;
        for (radius, edge) in radii.iter_mut().zip(around) {
            *radius = [(radius[0] - edge[0]).max(0.0), (radius[1] - edge[1]).max(0.0)];
        }
        Self { sides, radii }
    }

    /// Its outline, or nothing when it is empty.
    pub fn path(&self) -> Option<Path> {
        let mut builder = PathBuilder::new();
        self.add(&mut builder);
        builder.finish()
    }

    pub fn add(&self, path: &mut PathBuilder) {
        let [left, top, right, bottom] = self.sides;
        if right <= left || bottom <= top {
            return;
        }
        let [a, b, c, d] = self.radii;
        let far = 1.0 - QUARTER;
        path.move_to(left + a[0], top);
        path.line_to(right - b[0], top);
        path.cubic_to(right - b[0] * far, top, right, top + b[1] * far, right, top + b[1]);
        path.line_to(right, bottom - c[1]);
        path.cubic_to(right, bottom - c[1] * far, right - c[0] * far, bottom, right - c[0], bottom);
        path.line_to(left + d[0], bottom);
        path.cubic_to(left + d[0] * far, bottom, left, bottom - d[1] * far, left, bottom - d[1]);
        path.line_to(left, top + a[1]);
        path.cubic_to(left, top + a[1] * far, left + a[0] * far, top, left + a[0], top);
        path.close();
    }

    /// What is nearer to the side `side` than to the others: from the outer corners to those of `inner`.
    pub fn part(&self, side: usize, inner: &Self) -> Option<Path> {
        let corners =
            |[left, top, right, bottom]: [f32; 4]| [[left, top], [right, top], [right, bottom], [left, bottom]];
        let (outer, inner) = (corners(self.sides), corners(inner.sides));
        let next = (side + 1) % 4;
        let mut path = PathBuilder::new();
        path.move_to(outer[side][0], outer[side][1]);
        for [x, y] in [outer[next], inner[next], inner[side]] {
            path.line_to(x, y);
        }
        path.close();
        path.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::TextStyle;

    #[test]
    fn corners_that_do_not_fit_are_smaller() {
        let mut style = Style::new(TextStyle::default());
        style.radius = [Length::Px(80.0), Length::Px(20.0), Length::ZERO, Length::ZERO];
        let round = Round::new(&style, [0.0, 0.0, 50.0, 100.0]);
        assert_eq!(round.radii, [[40.0, 40.0], [10.0, 10.0], [0.0, 0.0], [0.0, 0.0]]);
        style.radius = [Length::Percent(50.0); 4];
        let round = Round::new(&style, [0.4, 0.0, 50.0, 100.0]);
        assert_eq!((round.sides, round.radii[0]), ([0.0, 0.0, 50.0, 100.0], [25.0, 50.0]));
        let inner = round.smaller([10.0, 5.0, 60.0, 30.0]);
        assert_eq!((inner.sides, inner.radii[0]), ([30.0, 10.0, 45.0, 40.0], [0.0, 40.0]));
        assert!(round.smaller([60.0; 4]).path().is_none());
    }
}
