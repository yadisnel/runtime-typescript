//! The points, the Bézier curves and the arcs that the reader of SVG needs, with the formulas of `kurbo`.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::ops::{Add, Mul, Sub};

/// The most times that a curve is halved to measure it.
const MOST_HALVINGS: usize = 20;

/// Weights and places of the Gauss-Legendre quadrature with 8 points, those above 0.
const GAUSS_8: [(f64, f64); 4] = [
    (0.3626837833783620, 0.1834346424956498),
    (0.3137066458778873, 0.5255324099163290),
    (0.2223810344533745, 0.7966664774136267),
    (0.1012285362903763, 0.9602898564975363),
];

/// The same with 16 points.
const GAUSS_16: [(f64, f64); 8] = [
    (0.1894506104550685, 0.0950125098376374),
    (0.1826034150449236, 0.2816035507792589),
    (0.1691565193950025, 0.4580167776572274),
    (0.1495959888165767, 0.6178762444026438),
    (0.1246289712555339, 0.7554044083550030),
    (0.0951585116824928, 0.8656312023878318),
    (0.0622535239386479, 0.9445750230732326),
    (0.0271524594117541, 0.9894009349916499),
];

/// The same with 24 points.
const GAUSS_24: [(f64, f64); 12] = [
    (0.1279381953467522, 0.0640568928626056),
    (0.1258374563468283, 0.1911188674736163),
    (0.1216704729278034, 0.3150426796961634),
    (0.1155056680537256, 0.4337935076260451),
    (0.1074442701159656, 0.5454214713888396),
    (0.0976186521041139, 0.6480936519369755),
    (0.0861901615319533, 0.7401241915785544),
    (0.0733464814110803, 0.8200019859739029),
    (0.0592985849154368, 0.8864155270044011),
    (0.0442774388174198, 0.9382745520027328),
    (0.0285313886289337, 0.9747285559713095),
    (0.0123412297999872, 0.9951872199970213),
];

/// A point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// To the right.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// The way from one point to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    /// To the right.
    pub x: f64,
    /// Down.
    pub y: f64,
}

impl Point {
    /// The origin.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// The point at `x` and `y`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The way from the origin.
    #[must_use]
    pub const fn to_vec2(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// The square of how far `other` is.
    #[must_use]
    pub fn distance_squared(self, other: Self) -> f64 {
        (self - other).hypot2()
    }

    fn midpoint(self, other: Self) -> Self {
        Self::new(0.5 * (self.x + other.x), 0.5 * (self.y + other.y))
    }
}

impl Vec2 {
    /// No way at all.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// The way of `x` and `y`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Its length.
    #[must_use]
    pub fn hypot(self) -> f64 {
        self.hypot2().sqrt()
    }

    fn hypot2(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    fn atan2(self) -> f64 {
        self.y.atan2(self.x)
    }

    const fn to_point(self) -> Point {
        Point::new(self.x, self.y)
    }

    /// The same way, turned `angle` radians.
    fn turned(self, angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self::new(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }
}

impl Sub for Point {
    type Output = Vec2;

    fn sub(self, other: Self) -> Vec2 {
        Vec2::new(self.x - other.x, self.y - other.y)
    }
}

impl Add<Vec2> for Point {
    type Output = Self;

    fn add(self, way: Vec2) -> Self {
        Self::new(self.x + way.x, self.y + way.y)
    }
}

impl Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Vec2 {
    type Output = Self;

    fn mul(self, times: f64) -> Self {
        Self::new(self.x * times, self.y * times)
    }
}

/// A straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where it starts.
    pub p0: Point,
    /// Where it ends.
    pub p1: Point,
}

impl Line {
    /// The line from `p0` to `p1`.
    #[must_use]
    pub const fn new(p0: Point, p1: Point) -> Self {
        Self { p0, p1 }
    }

    /// The point at `t`, from 0 to 1.
    #[must_use]
    pub fn eval(&self, t: f64) -> Point {
        self.p0 + (self.p1 - self.p0) * t
    }
}

/// A quadratic Bézier curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadBez {
    p0: Point,
    p1: Point,
    p2: Point,
}

impl QuadBez {
    /// The curve from `p0` to `p2`.
    #[must_use]
    pub const fn new(p0: Point, p1: Point, p2: Point) -> Self {
        Self { p0, p1, p2 }
    }

    /// The same curve as a cubic one.
    #[must_use]
    pub fn raise(&self) -> CubicBez {
        let third = |end: Point| end + (self.p1 - end) * (2.0 / 3.0);
        CubicBez::new(self.p0, third(self.p0), third(self.p2), self.p2)
    }
}

/// A cubic Bézier curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBez {
    /// Where it starts.
    pub p0: Point,
    /// Where it goes from its start.
    pub p1: Point,
    /// Where it comes to its end from.
    pub p2: Point,
    /// Where it ends.
    pub p3: Point,
}

impl CubicBez {
    /// The curve from `p0` to `p3`.
    #[must_use]
    pub const fn new(p0: Point, p1: Point, p2: Point, p3: Point) -> Self {
        Self { p0, p1, p2, p3 }
    }

    /// Its length, with an error below `accuracy`.
    #[must_use]
    pub fn arclen(&self, accuracy: f64) -> f64 {
        self.measured(accuracy, 0)
    }

    fn measured(&self, accuracy: f64, depth: usize) -> f64 {
        let (d03, d01) = (self.p3 - self.p0, self.p1 - self.p0);
        let (d12, d23) = (self.p2 - self.p1, self.p3 - self.p2);
        let excess = d01.hypot() + d12.hypot() + d23.hypot() - d03.hypot();
        let (dd1, dd2) = (d12 - d01, d23 - d12);
        // The first derivative at the middle, the second one, and half of the third one, all of them without a factor
        // of 3.
        let at_middle =
            Derivatives { first: (d01 + d23) * 0.25 + d12 * 0.5, second: (dd2 + dd1) * 0.5, third: (dd2 - dd1) * 0.25 };
        let bend = at_middle.bend();
        if (bend.powi(3) * 2.5e-6).min(3e-2) * excess < accuracy {
            return at_middle.length(&GAUSS_8);
        }
        if (bend.powi(6) * 1.5e-11).min(9e-3) * excess < accuracy {
            return at_middle.length(&GAUSS_16);
        }
        if (bend.powi(9) * 3.5e-16).min(3.5e-3) * excess < accuracy || depth >= MOST_HALVINGS {
            return at_middle.length(&GAUSS_24);
        }
        let (left, right) = self.halves();
        left.measured(accuracy * 0.5, depth + 1) + right.measured(accuracy * 0.5, depth + 1)
    }

    fn halves(&self) -> (Self, Self) {
        let [p0, p1, p2, p3] = [self.p0, self.p1, self.p2, self.p3].map(Point::to_vec2);
        let left = ((p0 + p1 * 2.0 + p2) * 0.25).to_point();
        let right = ((p1 + p2 * 2.0 + p3) * 0.25).to_point();
        let middle = left.midpoint(right);
        (
            Self::new(self.p0, self.p0.midpoint(self.p1), left, middle),
            Self::new(middle, right, self.p2.midpoint(self.p3), self.p3),
        )
    }
}

/// The derivatives of a cubic curve at its middle.
struct Derivatives {
    first: Vec2,
    second: Vec2,
    third: Vec2,
}

impl Derivatives {
    /// How much the curve bends, which says how many points its length needs.
    fn bend(&self) -> f64 {
        let at = |weight: f64, x: f64| {
            let speed = (self.first + self.second * x + self.third * (x * x)).hypot2();
            let turn = (self.second + self.third * (2.0 * x)).hypot2();
            weight * (turn / speed)
        };
        GAUSS_8.iter().map(|&(weight, x)| at(weight, -x) + at(weight, x)).sum()
    }

    fn length(&self, points: &[(f64, f64)]) -> f64 {
        let at = |&(weight, x): &(f64, f64)| {
            let even = self.first + self.third * (x * x);
            1.5 * weight * ((even + self.second * x).hypot() + (even - self.second * x).hypot())
        };
        points.iter().map(at).sum()
    }
}

/// An arc of an ellipse as a path of SVG writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgArc {
    /// Where it starts.
    pub from: Point,
    /// Where it ends.
    pub to: Point,
    /// The two radii.
    pub radii: Vec2,
    /// How much the ellipse is turned, in radians.
    pub x_rotation: f64,
    /// Whether it is the longer of the two arcs.
    pub large_arc: bool,
    /// Whether its angle grows.
    pub sweep: bool,
}

impl SvgArc {
    fn is_straight_line(&self) -> bool {
        self.radii.x.abs() <= 1e-5 || self.radii.y.abs() <= 1e-5 || self.from == self.to
    }
}

/// An arc of an ellipse by its centre and its angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    /// The centre.
    pub center: Point,
    /// The two radii.
    pub radii: Vec2,
    /// The angle of its start, in radians.
    pub start_angle: f64,
    /// The angle from its start to its end, in radians.
    pub sweep_angle: f64,
    /// How much the ellipse is turned, in radians.
    pub x_rotation: f64,
}

impl Arc {
    /// The arc that a path writes, or nothing when it is a straight line: SVG 1.1, F.6.5 and F.6.6.
    #[must_use]
    pub fn from_svg_arc(arc: &SvgArc) -> Option<Self> {
        if arc.is_straight_line() {
            return None;
        }
        let (sin, cos) = (arc.x_rotation % TAU).sin_cos();
        let half = (arc.from - arc.to) * 0.5;
        let middle = arc.from.midpoint(arc.to);
        let p = Vec2::new(cos * half.x + sin * half.y, -sin * half.x + cos * half.y);
        let radii = reaching(Vec2::new(arc.radii.x.abs(), arc.radii.y.abs()), p);
        let center = center(radii, p, arc.large_arc == arc.sweep);
        let angle = |x: f64, y: f64| Vec2::new((x - center.x) / radii.x, (y - center.y) / radii.y).atan2();
        let start_angle = angle(p.x, p.y);
        let sweep_angle = (angle(-p.x, -p.y) - start_angle) % TAU;
        let turn = match arc.sweep {
            true if sweep_angle < 0.0 => TAU,
            false if sweep_angle > 0.0 => -TAU,
            _ => 0.0,
        };
        Some(Self {
            center: Point::new(cos * center.x - sin * center.y + middle.x, sin * center.x + cos * center.y + middle.y),
            radii,
            start_angle,
            sweep_angle: sweep_angle + turn,
            x_rotation: arc.x_rotation,
        })
    }

    /// Calls `each` with the three last points of each cubic curve of the arc, with an error below `tolerance`.
    pub fn to_cubic_beziers(self, tolerance: f64, mut each: impl FnMut(Point, Point, Point)) {
        let scaled = self.radii.x.max(self.radii.y) / tolerance;
        let in_a_turn = (1.1163 * scaled).powf(1.0 / 6.0).max(3.999_999);
        let count = (in_a_turn * self.sweep_angle.abs() * (1.0 / (2.0 * PI))).ceil();
        let step = self.sweep_angle / count;
        let arm = (4.0 / 3.0) * (0.25 * step).abs().tan() * self.sweep_angle.signum();
        let (mut angle, mut start) = (self.start_angle, self.sample(self.start_angle));
        for _ in 0..count as usize {
            let next = angle + step;
            let end = self.sample(next);
            let first = start + self.sample(angle + FRAC_PI_2) * arm;
            let second = end - self.sample(next + FRAC_PI_2) * arm;
            each(self.center + first, self.center + second, self.center + end);
            (angle, start) = (next, end);
        }
    }

    /// The way from the centre to the point of the ellipse at `angle`.
    fn sample(&self, angle: f64) -> Vec2 {
        let (sin, cos) = angle.sin_cos();
        Vec2::new(self.radii.x * cos, self.radii.y * sin).turned(self.x_rotation)
    }
}

/// `radii`, made larger when the ellipse does not reach `p`.
fn reaching(radii: Vec2, p: Vec2) -> Vec2 {
    let far = p.x * p.x / (radii.x * radii.x) + p.y * p.y / (radii.y * radii.y);
    if far > 1.0 { radii * far.sqrt() } else { radii }
}

/// The centre of the ellipse of `radii` that goes through `p` and its opposite, before it is turned.
fn center(radii: Vec2, p: Vec2, is_before: bool) -> Vec2 {
    let (both, across, along) = (radii.x * radii.y, radii.x * p.y, radii.y * p.x);
    let sum = across * across + along * along;
    let size = ((both * both - sum) / sum).abs().sqrt();
    let signed = if is_before { -size } else { size };
    Vec2::new(signed * across / radii.y, -signed * along / radii.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quarter() -> SvgArc {
        SvgArc {
            from: Point::new(1.0, 0.0),
            to: Point::new(0.0, 1.0),
            radii: Vec2::new(1.0, 1.0),
            x_rotation: 0.0,
            large_arc: false,
            sweep: true,
        }
    }

    #[test]
    fn the_length_of_a_parabola_has_the_accuracy_asked() {
        let at = |x: f64, y: f64| Point::new(x, y);
        let curve = CubicBez::new(at(0.0, 0.0), at(1.0 / 3.0, 0.0), at(2.0 / 3.0, 1.0 / 3.0), at(1.0, 1.0));
        let length = 0.5 * 5.0_f64.sqrt() + 0.25 * (2.0 + 5.0_f64.sqrt()).ln();
        for power in 0..12 {
            let accuracy = 0.1_f64.powi(power);
            assert!((curve.arclen(accuracy) - length).abs() < accuracy, "{accuracy}");
        }
    }

    #[test]
    fn a_sharp_curve_is_halved() {
        let at = |x: f64, y: f64| Point::new(x, y);
        let loops = CubicBez::new(at(0.0, 0.0), at(100.0, 1.0), at(-99.0, 1.0), at(1.0, 0.0));
        let steps = 100_000;
        let place = |step: i32| {
            let t = f64::from(step) / f64::from(steps);
            let left = 1.0 - t;
            let [a, b, c, d] = [left.powi(3), 3.0 * left * left * t, 3.0 * left * t * t, t.powi(3)];
            at(100.0 * b - 99.0 * c + d, b + c + a * 0.0)
        };
        let length: f64 = (0..steps).map(|step| (place(step + 1) - place(step)).hypot()).sum();
        assert!((loops.arclen(1e-6) - length).abs() < 1e-3, "{} {length}", loops.arclen(1e-6));
    }

    #[test]
    fn a_quadratic_curve_is_the_same_as_a_cubic_one() {
        let at = |x: f64, y: f64| Point::new(x, y);
        let cubic = QuadBez::new(at(0.0, 0.0), at(3.0, 3.0), at(6.0, 0.0)).raise();
        assert_eq!(cubic, CubicBez::new(at(0.0, 0.0), at(2.0, 2.0), at(4.0, 2.0), at(6.0, 0.0)));
    }

    #[test]
    fn a_quarter_of_a_circle_has_its_centre_and_its_angles() {
        let arc = Arc::from_svg_arc(&quarter()).unwrap();
        assert!(arc.center.to_vec2().hypot() < 1e-12, "{arc:?}");
        assert!(arc.start_angle.abs() < 1e-12 && (arc.sweep_angle - FRAC_PI_2).abs() < 1e-12, "{arc:?}");
        let backwards = Arc::from_svg_arc(&SvgArc { large_arc: true, sweep: false, ..quarter() }).unwrap();
        assert!((backwards.sweep_angle + 3.0 * FRAC_PI_2).abs() < 1e-12, "{backwards:?}");
    }

    #[test]
    fn the_curves_of_an_arc_end_where_it_does_and_stay_on_the_circle() {
        let mut ends = Vec::new();
        Arc::from_svg_arc(&SvgArc { large_arc: true, sweep: false, ..quarter() })
            .unwrap()
            .to_cubic_beziers(1e-6, |_, _, end| ends.push(end));
        assert!(ends.len() > 3);
        assert!(ends.iter().all(|end| ((*end - Point::new(1.0, 1.0)).hypot() - 1.0).abs() < 1e-9));
        assert!((*ends.last().unwrap() - Point::new(0.0, 1.0)).hypot() < 1e-9);
    }

    #[test]
    fn radii_that_are_too_small_grow_and_those_of_zero_make_a_line() {
        let small = Arc::from_svg_arc(&SvgArc { radii: Vec2::new(0.1, 0.1), ..quarter() }).unwrap();
        assert!((small.radii.x - 0.5_f64.sqrt()).abs() < 1e-12);
        assert_eq!(Arc::from_svg_arc(&SvgArc { radii: Vec2::ZERO, ..quarter() }), None);
        assert_eq!(Arc::from_svg_arc(&SvgArc { to: quarter().from, ..quarter() }), None);
    }

    #[test]
    fn a_line_has_the_point_between_its_ends() {
        assert_eq!(Line::new(Point::ZERO, Point::new(4.0, 8.0)).eval(0.25), Point::new(1.0, 2.0));
    }
}
