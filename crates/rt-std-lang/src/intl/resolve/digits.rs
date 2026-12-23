//! Which digits of a number are shown: `SetNumberFormatDigitOptions` of ECMA-402.

use super::{InvalidOptions, Options, meant, names};
use crate::intl::decimal::{DigitOptions, Mode, Precision};

/// `roundingPriority`.
const AUTO: &str = "auto";
const MORE: &str = "morePrecision";
const LESS: &str = "lessPrecision";
/// `trailingZeroDisplay`.
const STRIP: &str = "stripIfInteger";

const MODES: [(&str, Mode); 9] = [
    ("halfExpand", Mode::HalfExpand),
    ("ceil", Mode::Ceil),
    ("floor", Mode::Floor),
    ("expand", Mode::Expand),
    ("trunc", Mode::Trunc),
    ("halfCeil", Mode::HalfCeil),
    ("halfFloor", Mode::HalfFloor),
    ("halfTrunc", Mode::HalfTrunc),
    ("halfEven", Mode::HalfEven),
];

/// The steps that the last digit can go in.
const INCREMENTS: [u16; 15] = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000];
/// The most digits of the whole part and the most significant ones, and the most after the point.
const MOST_DIGITS: u16 = 21;
const MOST_FRACTION: u16 = 100;
/// The significant ones of a compact number.
const COMPACT_DIGITS: (u16, u16) = (1, 2);

/// The options of the digits, completed.
pub(super) struct Digits {
    integer: u16,
    fraction: Option<(u16, u16)>,
    significant: Option<(u16, u16)>,
    increment: u16,
    mode: &'static str,
    priority: &'static str,
    trailing: &'static str,
}

impl Digits {
    /// The digits that `asked` says. `usual` are those after the point when it does not.
    pub(super) fn new(asked: &Options, usual: (u16, u16), is_compact: bool) -> Result<Digits, InvalidOptions> {
        let integer = asked.between("minimumIntegerDigits", 1, MOST_DIGITS)?.unwrap_or(1);
        let increment = asked.between("roundingIncrement", 1, INCREMENTS[INCREMENTS.len() - 1])?.unwrap_or(1);
        if !INCREMENTS.contains(&increment) {
            return Err(InvalidOptions::Range("roundingIncrement value is out of range.".to_owned()));
        }
        let mode = asked.one_or_first("roundingMode", &names(&MODES))?;
        let priority = asked.one_or_first("roundingPriority", &[AUTO, MORE, LESS])?;
        let trailing = asked.one_or_first("trailingZeroDisplay", &[AUTO, STRIP])?;
        let mut digits = Digits { integer, fraction: None, significant: None, increment, mode, priority, trailing };
        let usual = if increment == 1 { usual } else { (usual.0, usual.0) };
        let has = |least: &str, most: &str| asked.get(least).or(asked.get(most)).is_some();
        let has_significant = has("minimumSignificantDigits", "maximumSignificantDigits");
        let has_fraction = has("minimumFractionDigits", "maximumFractionDigits");
        let needs_significant = priority != AUTO || has_significant;
        let needs_fraction = priority != AUTO || !(needs_significant || (!has_fraction && is_compact));
        if needs_significant {
            let least = asked.between("minimumSignificantDigits", 1, MOST_DIGITS)?.unwrap_or(1);
            let most = asked.between("maximumSignificantDigits", least, MOST_DIGITS)?.unwrap_or(MOST_DIGITS);
            digits.significant = Some((least, most));
        }
        if needs_fraction {
            digits.fraction = Some(fraction(asked, usual)?);
        }
        if !needs_significant && !needs_fraction {
            digits.fraction = Some((0, 0));
            digits.significant = Some(COMPACT_DIGITS);
            digits.priority = MORE;
        }
        digits.with_increment()
    }

    /// Steps other than 1 need a fixed count of digits after the point.
    fn with_increment(self) -> Result<Digits, InvalidOptions> {
        if self.increment == 1 {
            return Ok(self);
        }
        match (self.fraction, self.significant) {
            (Some((least, most)), None) if least == most => Ok(self),
            (Some(_), None) => Err(InvalidOptions::Range(
                "roundingIncrement needs minimumFractionDigits and maximumFractionDigits to be equal.".to_owned(),
            )),
            _ => Err(InvalidOptions::Type("roundingIncrement needs the digits after the point.".to_owned())),
        }
    }

    /// Adds the options of the count of digits.
    pub(super) fn put_counts(&self, resolved: &mut Options) {
        resolved.put("minimumIntegerDigits", self.integer);
        resolved.put_some("minimumFractionDigits", self.fraction.map(|(least, _)| least));
        resolved.put_some("maximumFractionDigits", self.fraction.map(|(_, most)| most));
        resolved.put_some("minimumSignificantDigits", self.significant.map(|(least, _)| least));
        resolved.put_some("maximumSignificantDigits", self.significant.map(|(_, most)| most));
    }

    /// Adds those of the rounding.
    pub(super) fn put_rounding(&self, resolved: &mut Options) {
        resolved.put("roundingIncrement", self.increment);
        resolved.put("roundingMode", self.mode);
        resolved.put("roundingPriority", self.priority);
        resolved.put("trailingZeroDisplay", self.trailing);
    }
}

/// The least and the most digits after the point.
fn fraction(asked: &Options, usual: (u16, u16)) -> Result<(u16, u16), InvalidOptions> {
    let least = asked.between("minimumFractionDigits", 0, MOST_FRACTION)?;
    let most = asked.between("maximumFractionDigits", 0, MOST_FRACTION)?;
    match (least, most) {
        (None, None) => Ok(usual),
        (None, Some(most)) => Ok((usual.0.min(most), most)),
        (Some(least), None) => Ok((least, usual.1.max(least))),
        (Some(least), Some(most)) if least <= most => Ok((least, most)),
        _ => Err(InvalidOptions::Range("maximumFractionDigits value is out of range.".to_owned())),
    }
}

/// The digits of resolved options.
pub(super) fn digit_options(options: &Options) -> DigitOptions {
    let pair = |least: &str, most: &str| (options.number(least), options.number(most));
    let fraction = pair("minimumFractionDigits", "maximumFractionDigits");
    let significant = pair("minimumSignificantDigits", "maximumSignificantDigits");
    let has_fraction = options.get("maximumFractionDigits").is_some();
    DigitOptions {
        precision: match options.get("roundingPriority") {
            Some(MORE) => Precision::More { fraction, significant },
            Some(LESS) => Precision::Less { fraction, significant },
            _ if has_fraction => Precision::Fraction(fraction.0, fraction.1),
            _ => Precision::Significant(significant.0, significant.1),
        },
        integer: options.number("minimumIntegerDigits"),
        mode: meant(&MODES, options, "roundingMode").unwrap_or(Mode::HalfExpand),
        increment: options.number("roundingIncrement"),
        strip_if_integer: options.get("trailingZeroDisplay") == Some(STRIP),
    }
}
