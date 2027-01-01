//! Paths that go far beyond the surface where they are painted.

use rt_raster::skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PathStroker, Pixmap, Premultiplied as _, Stroke, StrokeDash,
    Transform,
};

const WIDTH: u32 = 100;
const HEIGHT: u32 = 60;

fn paint(is_smooth: bool) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(200, 30, 60, 255);
    paint.anti_alias = is_smooth;
    paint
}

fn surface() -> Pixmap {
    Pixmap::new(WIDTH, HEIGHT).unwrap()
}

fn path(build: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut builder = PathBuilder::new();
    build(&mut builder);
    builder.finish().unwrap()
}

fn stroke(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

#[test]
fn a_line_that_goes_far_up_is_stroked() {
    let line = path(|to| {
        to.move_to(50.0, 52.0);
        to.line_to(50.0, -1.0e27);
    });
    let mut pixels = surface();
    pixels.as_mut().stroke_path(&line, &paint(true), &stroke(17.0), Transform::identity(), None);
    assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
}

#[test]
fn a_curve_with_its_ends_far_away_is_filled() {
    let curve = path(|to| {
        to.move_to(100.000_66, 59.999_78);
        to.quad_to(-1_420.254_5, -3.759_470_3e12, 80.973_6, -1.080_281_4e12);
        to.close();
        to.quad_to(8369.049, 60.0, 0.000_397_604_83, 3_351_778.3);
        to.close();
    });
    for is_smooth in [true, false] {
        surface().as_mut().fill_path(&curve, &paint(is_smooth), FillRule::EvenOdd, Transform::identity(), None);
    }
}

#[test]
fn a_thin_line_over_the_right_side_stays_in_its_row() {
    let line = path(|to| {
        to.move_to(100.0, 10.0);
        to.line_to(100.0, 60.0);
    });
    let mut pixels = surface();
    pixels.as_mut().stroke_path(
        &line,
        &paint(false),
        &Stroke { width: 0.0, ..Stroke::default() },
        Transform::identity(),
        None,
    );
    assert!(pixels.pixels().iter().all(|pixel| pixel.alpha() == 0));
}

#[test]
fn a_thin_curve_that_goes_far_away_ends_in_the_last_row() {
    let curve = path(|to| {
        to.move_to(0.0, 300.0);
        to.quad_to(85.559_45, -183.363_53, 331.285, -5.027_069_7e15);
        to.close();
        to.line_to(-285_261.78, 2.788_702e24);
    });
    let mut pixels = Pixmap::new(300, 300).unwrap();
    let thin = Stroke { width: 0.0, line_cap: LineCap::Round, ..Stroke::default() };
    pixels.as_mut().stroke_path(&curve, &paint(false), &thin, Transform::identity(), None);
    // Where the curve is over the surface, it is at the left of the second column.
    assert!((1..300).all(|x| (0..300).all(|y| pixels.pixel(x, y).unwrap().alpha() == 0)));
}

#[test]
fn a_thin_curve_at_the_end_of_the_numbers_is_left_out() {
    let curve = path(|to| {
        to.move_to(511.999_15, 4096.0);
        to.quad_to(240.100_16, 31_136_474.0, 137.850_37, -2.596_217e32);
        to.quad_to(512.0, 1_401.898_7, 390.0, -13_307.844);
    });
    let transform = Transform::from_row(-0.000_428_017_1, 0.0, 0.0, 920_355.5, 0.0, 0.0);
    let mut pixels = Pixmap::new(512, 4096).unwrap();
    let thin = Stroke { width: 0.0, line_cap: LineCap::Round, ..Stroke::default() };
    pixels.as_mut().stroke_path(&curve, &paint(true), &thin, transform, None);
    // It is at the left of the surface, or in its first columns.
    assert!((2..512).all(|x| (0..4096).all(|y| pixels.pixel(x, y).unwrap().alpha() == 0)));
}

#[test]
fn a_curve_that_is_very_enlarged_has_a_bounded_outline() {
    let curve = path(|to| {
        to.move_to(10.0, 10.0);
        to.cubic_to(300.0, 20.0, -20.0, 200.0, 250.0, 280.0);
    });
    let outline = |scale: f32| PathStroker::new().stroke(&curve, &stroke(40.0), scale).unwrap().len();
    assert!(outline(1e6) > outline(1.0));
    assert!(outline(1e30) < 20_000, "{}", outline(1e30));

    let dashed = curve.dash(&StrokeDash::new(vec![100.0, 100.0], 0.0).unwrap(), 1e30).unwrap();
    assert!(dashed.len() < 100, "{}", dashed.len());
}

/// Numbers that are always the same.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    /// Less than 1.
    fn part(&mut self) -> f32 {
        self.below(1 << 24) as f32 / (1 << 24) as f32
    }

    /// A place in a side of `length` pixels, near one of its ends or far away.
    fn place(&mut self, length: u32) -> f32 {
        let length = length as f32;
        let sign = if self.below(2) == 0 { 1.0 } else { -1.0 };
        match self.below(8) {
            0 => length,
            1 => length + sign * self.part() * 1e-3,
            2 => sign * self.part() * 1e-3,
            3 | 4 => self.part() * length,
            5 => sign * self.part() * length * 4.0,
            6 => sign * self.part() * 4_194_304.0,
            _ => sign * 10_f32.powf(self.part() * 38.0),
        }
    }

    fn path(&mut self) -> Option<Path> {
        let mut to = PathBuilder::new();
        to.move_to(self.place(WIDTH), self.place(HEIGHT));
        for _ in 0..=self.below(4) {
            let [a, b, c] = [(); 3].map(|()| (self.place(WIDTH), self.place(HEIGHT)));
            match self.below(4) {
                0 => to.line_to(a.0, a.1),
                1 => to.quad_to(a.0, a.1, b.0, b.1),
                2 => to.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1),
                _ => to.close(),
            }
        }
        to.finish()
    }
}

#[test]
fn edges_that_cross_in_each_row_fill_what_their_rule_says() {
    const SIDE: (u32, u32) = (4000, 400);
    /// How near an edge the centre of a pixel may be on either side, for the fixed point of the painter.
    const NEAR: f64 = 0.1;

    let mut numbers = Numbers(4242);
    let ends: Vec<f32> = (0..1500).map(|_| (numbers.part() * SIDE.0 as f32).floor()).collect();
    let height = |at: usize| if at.is_multiple_of(2) { 0.0 } else { SIDE.1 as f32 };
    let zigzag = path(|to| {
        to.move_to(ends[0], height(0));
        for (at, &x) in ends.iter().enumerate().skip(1) {
            to.line_to(x, height(at));
        }
        to.close();
    });
    let mut pixels = Pixmap::new(SIDE.0, SIDE.1).unwrap();
    pixels.as_mut().fill_path(&zigzag, &paint(false), FillRule::EvenOdd, Transform::identity(), None);

    let mut compared = 0;
    for row in (0..SIDE.1).step_by(37) {
        let down = (f64::from(row) + 0.5) / f64::from(SIDE.1);
        // The last point and the first one are at the bottom and at the top, so the closing edge crosses too.
        let mut crossed: Vec<f64> = (0..ends.len())
            .map(|at| {
                let (one, other) = (f64::from(ends[at]), f64::from(ends[(at + 1) % ends.len()]));
                let (top, bottom) = if at.is_multiple_of(2) { (one, other) } else { (other, one) };
                top + (bottom - top) * down
            })
            .collect();
        crossed.sort_by(f64::total_cmp);
        for column in 0..SIDE.0 {
            let x = f64::from(column) + 0.5;
            let before = crossed.partition_point(|&edge| edge < x);
            if crossed.partition_point(|&edge| edge < x - NEAR) != crossed.partition_point(|&edge| edge < x + NEAR) {
                continue;
            }
            compared += 1;
            let is_filled = pixels.pixel(column, row).unwrap().alpha() != 0;
            assert_eq!(is_filled, before % 2 == 1, "column {column} of row {row}");
        }
    }
    assert!(compared > 20_000, "{compared}");
}

#[test]
fn tiny_dashes_without_gaps_paint_the_whole_line() {
    let line = path(|to| {
        to.move_to(10.0, 30.0);
        to.cubic_to(30.0, 10.0, 60.0, 50.0, 90.0, 30.0);
    });
    let dash = StrokeDash::new(vec![0.002, 0.0], 0.0);
    let mut pixels = surface();
    let dashed = Stroke { dash, ..stroke(8.0) };
    pixels.as_mut().stroke_path(&line, &paint(false), &dashed, Transform::identity(), None);
    assert!((12..88).all(|x| (0..HEIGHT).any(|y| pixels.pixel(x, y).unwrap().alpha() != 0)));
}

#[test]
fn no_path_is_painted_out_of_the_surface() {
    let mut numbers = Numbers(88_172_645_463_325_252);
    let mut pixels = surface();
    for _ in 0..4000 {
        let Some(path) = numbers.path() else { continue };
        let paint = paint(numbers.below(3) != 0);
        let width = numbers.place(20).abs();
        pixels.as_mut().fill_path(&path, &paint, FillRule::EvenOdd, Transform::identity(), None);
        for width in [width, 0.7] {
            pixels.as_mut().stroke_path(&path, &paint, &stroke(width), Transform::identity(), None);
        }
    }
}
