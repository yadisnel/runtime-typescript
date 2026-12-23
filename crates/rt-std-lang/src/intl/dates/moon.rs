//! The calendars of China and Korea: the months start at the new moon, and the one without a term of the sun is a leap
//! month. The new moon and the place of the sun are those of Meeus, *Astronomical Algorithms*, chapters 49 and 25.

use super::calendar::{Day, gregorian, start_of_gregorian};

/// 2000-01-01 at noon, counted in days from 1970-01-01.
const J2000: f64 = 10_957.5;
/// The new moon of 2000-01-06, counted as the days of Julius from 2000-01-01 at noon.
const FIRST_NEW_MOON: f64 = 5.097_66;
const SYNODIC_MONTH: f64 = 29.530_588_861;
/// The new moons of a century of Julius.
const MOONS_PER_CENTURY: f64 = 1_236.85;
const DAYS_PER_CENTURY: f64 = 36_525.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
/// The years between the first of the first cycle of 60 and the common era.
const BEFORE_FIRST_CYCLE: i64 = 2_636;
/// The degrees between two terms of the sun that name a month.
const TERM: f64 = 30.0;

/// The terms of the new moon: the days, the power of the eccentricity, and how many times the sun's anomaly, the
/// moon's anomaly and the argument of latitude go in the angle.
const NEW_MOON_TERMS: [(f64, i32, [f64; 3]); 24] = [
    (-0.407_20, 0, [0.0, 1.0, 0.0]),
    (0.172_41, 1, [1.0, 0.0, 0.0]),
    (0.016_08, 0, [0.0, 2.0, 0.0]),
    (0.010_39, 0, [0.0, 0.0, 2.0]),
    (0.007_39, 1, [-1.0, 1.0, 0.0]),
    (-0.005_14, 1, [1.0, 1.0, 0.0]),
    (0.002_08, 2, [2.0, 0.0, 0.0]),
    (-0.001_11, 0, [0.0, 1.0, -2.0]),
    (-0.000_57, 0, [0.0, 1.0, 2.0]),
    (0.000_56, 1, [1.0, 2.0, 0.0]),
    (-0.000_42, 0, [0.0, 3.0, 0.0]),
    (0.000_42, 1, [1.0, 0.0, 2.0]),
    (0.000_38, 1, [1.0, 0.0, -2.0]),
    (-0.000_24, 1, [-1.0, 2.0, 0.0]),
    (-0.000_07, 0, [2.0, 1.0, 0.0]),
    (0.000_04, 0, [0.0, 2.0, -2.0]),
    (0.000_04, 0, [3.0, 0.0, 0.0]),
    (0.000_03, 0, [1.0, 1.0, -2.0]),
    (0.000_03, 0, [0.0, 2.0, 2.0]),
    (-0.000_03, 0, [1.0, 1.0, 2.0]),
    (0.000_03, 0, [-1.0, 1.0, 2.0]),
    (-0.000_02, 0, [-1.0, 1.0, -2.0]),
    (-0.000_02, 0, [1.0, 3.0, 0.0]),
    (0.000_02, 0, [0.0, 4.0, 0.0]),
];
/// The terms of the planets: the days, the angle at the first new moon and how much it grows with each one.
const PLANET_TERMS: [(f64, f64, f64); 14] = [
    (0.000_325, 299.77, 0.107_408),
    (0.000_165, 251.88, 0.016_321),
    (0.000_164, 251.83, 26.651_886),
    (0.000_126, 349.42, 36.412_478),
    (0.000_110, 84.66, 18.206_239),
    (0.000_062, 141.74, 53.303_771),
    (0.000_060, 207.14, 2.453_732),
    (0.000_056, 154.84, 7.306_860),
    (0.000_047, 34.52, 27.261_239),
    (0.000_042, 207.19, 0.121_824),
    (0.000_040, 291.34, 1.844_379),
    (0.000_037, 161.72, 24.198_154),
    (0.000_035, 239.56, 25.513_099),
    (0.000_023, 331.55, 3.592_518),
];

/// Whose midnight starts the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    China,
    Korea,
}

impl Place {
    /// How far ahead of Greenwich the clock of the calendar was, in days.
    fn offset(self, day: i64) -> f64 {
        let hours = match self {
            Place::Korea if day >= start_of_gregorian(1912) => 9.0,
            Place::Korea if (start_of_gregorian(1897)..start_of_gregorian(1898)).contains(&day) => 7.0,
            _ => 8.0,
        };
        hours / 24.0
    }
}

fn sine(degrees: f64) -> f64 {
    rt_libm::sin((degrees % 360.0).to_radians())
}

/// The value at `x` of the polynomial with these coefficients, the constant first.
fn polynomial(coefficients: &[f64], x: f64) -> f64 {
    coefficients.iter().rev().fold(0.0, |value, coefficient| value * x + coefficient)
}

/// How many days a clock that never slows is ahead of the earth, by the polynomials of Espenak and Meeus.
fn clock_ahead(day: f64) -> f64 {
    let year = 2_000.0 + (day - J2000) / 365.242_5;
    let seconds = match year {
        ..1_800.0 | 2_150.0.. => polynomial(&[-20.0, 0.0, 32.0], (year - 1_820.0) / 100.0),
        ..1_900.0 => {
            let t = (year - 1_860.0) / 40.0;
            polynomial(&[7.62, 22.9, -10.0, -4.0, -3.0], t)
        }
        ..1_920.0 => polynomial(&[-2.79, 1.494_119, -0.059_893_9, 0.006_196_6, -0.000_197], year - 1_900.0),
        ..1_941.0 => polynomial(&[21.20, 0.844_93, -0.076_1, 0.002_093_6], year - 1_920.0),
        ..1_961.0 => polynomial(&[29.07, 0.407, -1.0 / 233.0, 1.0 / 2_547.0], year - 1_950.0),
        ..1_986.0 => polynomial(&[45.45, 1.067, -1.0 / 260.0, -1.0 / 718.0], year - 1_975.0),
        ..2_005.0 => polynomial(&[63.86, 0.334_5, -0.060_374, 0.001_727_5], year - 2_000.0),
        ..2_050.0 => polynomial(&[62.92, 0.322_17, 0.005_589], year - 2_000.0),
        _ => polynomial(&[-20.0, 0.0, 32.0], (year - 1_820.0) / 100.0) - 0.562_8 * (2_150.0 - year),
    };
    seconds / SECONDS_PER_DAY
}

/// The moment of the new moon `number`, the 0 being the one of 2000-01-06, in days from 1970-01-01.
fn new_moon(number: f64) -> f64 {
    let centuries = number / MOONS_PER_CENTURY;
    let eccentricity = polynomial(&[1.0, -0.002_516, -0.000_007_4], centuries);
    let sun = 2.553_4 + 29.105_356_70 * number - 0.000_001_4 * centuries * centuries;
    let moon = 201.564_3 + 385.816_935_28 * number + 0.010_758_2 * centuries * centuries;
    let latitude = 160.710_8 + 390.670_502_84 * number - 0.001_611_8 * centuries * centuries;
    let node = 124.774_6 - 1.563_755_88 * number + 0.002_067_2 * centuries * centuries;
    let of_moon = NEW_MOON_TERMS.iter().map(|(days, power, [by_sun, by_moon, by_latitude])| {
        days * eccentricity.powi(*power) * sine(by_sun * sun + by_moon * moon + by_latitude * latitude)
    });
    let of_planets = PLANET_TERMS.iter().map(|(days, angle, growth)| days * sine(angle + growth * number));
    let mean = FIRST_NEW_MOON + SYNODIC_MONTH * number + 0.000_154_37 * centuries * centuries;
    let moment = J2000 + mean + of_moon.sum::<f64>() + of_planets.sum::<f64>() - 0.000_17 * sine(node);
    moment - clock_ahead(moment)
}

/// The longitude of the sun at a moment, in degrees from 0 to 360.
fn sun_at(moment: f64) -> f64 {
    let centuries = (moment + clock_ahead(moment) - J2000) / DAYS_PER_CENTURY;
    let mean = polynomial(&[280.466_46, 36_000.769_83, 0.000_303_2], centuries);
    let anomaly = polynomial(&[357.529_11, 35_999.050_29, -0.000_153_7], centuries);
    let center = polynomial(&[1.914_602, -0.004_817, -0.000_014], centuries) * sine(anomaly)
        + (0.019_993 - 0.000_101 * centuries) * sine(2.0 * anomaly)
        + 0.000_289 * sine(3.0 * anomaly);
    let node = 125.04 - 1_934.136 * centuries;
    (mean + center - 0.005_69 - 0.004_78 * sine(node)).rem_euclid(360.0)
}

/// Added to a number under 2^51, it leaves the units in the last bits.
const UNITS_LAST: f64 = 6_755_399_441_055_744.0;

/// The whole days of a number of them.
fn whole(days: f64) -> i64 {
    (days.floor() + UNITS_LAST).to_bits().cast_signed() - UNITS_LAST.to_bits().cast_signed()
}

/// A day as a number with fractions. Those of a `Date` fit in 32 bits.
fn moment(day: i64) -> f64 {
    f64::from(i32::try_from(day).unwrap_or_default())
}

/// A calendar at a place.
struct Months(Place);

impl Months {
    /// The day of the new moon `number`.
    fn start(&self, number: i64) -> i64 {
        let at = new_moon(moment(number));
        whole(at + self.0.offset(whole(at)))
    }

    /// The number of the last new moon at or before `day`.
    fn at(&self, day: i64) -> i64 {
        let mut number = whole((moment(day) - J2000 - FIRST_NEW_MOON) / SYNODIC_MONTH) + 1;
        while self.start(number) > day {
            number -= 1;
        }
        number
    }

    /// The term of the sun at the start of `day`, from 0 to 11.
    fn term(&self, day: i64) -> i64 {
        whole(sun_at(moment(day) - self.0.offset(day)) / TERM)
    }

    /// The day of the solstice of December of a Gregorian year.
    fn solstice(&self, year: i64) -> i64 {
        let mut day = start_of_gregorian(year + 1) - 16;
        // The term 9 starts at the solstice, at 270 degrees.
        while self.term(day + 1) != 9 {
            day += 1;
        }
        day
    }

    /// Whether no term starts in the month of the new moon `number`.
    fn has_no_term(&self, number: i64) -> bool {
        self.term(self.start(number)) == self.term(self.start(number + 1))
    }
}

/// What the calendar of `place` calls a day.
pub(super) fn day(day: i64, place: Place) -> Day {
    let months = Months(place);
    let (year, gregorian_month, _) = gregorian(day);
    let solstice = months.solstice(year);
    let (before, after) =
        if day < solstice { (months.solstice(year - 1), solstice) } else { (solstice, months.solstice(year + 1)) };
    // The solstice is always in the month 11.
    let [first, last, own] = [before, after, day].map(|day| months.at(day));
    let leap = if last - first == 13 { (first + 1..last).find(|number| months.has_no_term(*number)) } else { None };
    let passed = own - first - i64::from(leap.is_some_and(|leap| leap <= own));
    let month = (passed + 10) % 12;
    let is_next_year = month < 10 || gregorian_month > 6;
    let related_year = if is_next_year { year } else { year - 1 };
    let cyclic = usize::try_from((related_year - 4).rem_euclid(60)).unwrap_or_default();
    Day {
        era: usize::try_from((related_year + BEFORE_FIRST_CYCLE).div_euclid(60) + 1).unwrap_or_default(),
        year: i64::try_from(cyclic).unwrap_or_default() + 1,
        related_year,
        cyclic,
        month: usize::try_from(month).unwrap_or_default(),
        is_leap_month: leap == Some(own),
        is_leap_year: leap.is_some(),
        day: day - months.start(own) + 1,
    }
}
