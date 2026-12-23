//! The digits of a value with each option.

use rt_std_lang::intl::decimal::{Decimal, DigitOptions, Mode, Precision};

fn mode(name: &str) -> Mode {
    match name {
        "ceil" => Mode::Ceil,
        "floor" => Mode::Floor,
        "expand" => Mode::Expand,
        "trunc" => Mode::Trunc,
        "halfCeil" => Mode::HalfCeil,
        "halfFloor" => Mode::HalfFloor,
        "halfExpand" => Mode::HalfExpand,
        "halfTrunc" => Mode::HalfTrunc,
        "halfEven" => Mode::HalfEven,
        other => panic!("{other} is not a mode"),
    }
}

fn shown(value: &Decimal, options: &DigitOptions) -> String {
    let shown = value.shown(options);
    let (sign, point) = (if shown.negative { "-" } else { "" }, if shown.fraction.is_empty() { "" } else { "." });
    format!("{sign}{}{point}{}", shown.integer, shown.fraction)
}

#[test]
fn the_digits_are_those_of_node() {
    let mut wrong = Vec::new();
    for line in include_str!("digits.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let number = |at: usize| all[at].parse::<u8>().unwrap();
        let (fraction, significant) = ((number(1), number(2)), (number(3), number(4)));
        let options = DigitOptions {
            precision: match all[5] {
                "auto" => Precision::Significant(significant.0, significant.1),
                "fraction" => Precision::Fraction(fraction.0, fraction.1),
                "morePrecision" => Precision::More { fraction, significant },
                _ => Precision::Less { fraction, significant },
            },
            integer: number(6),
            mode: mode(all[7]),
            increment: all[8].parse().unwrap(),
            strip_if_integer: all[9] == "stripIfInteger",
        };
        let given = shown(&Decimal::parse(all[0]).unwrap(), &options);
        if given != all[10] {
            wrong.push(format!("{line}\n    gives {given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_number_is_read() {
    let read = |text: &str| Decimal::parse(text).map(|value| shown(&value, &all_digits()));
    for (text, wanted) in [("12.50e3", "12500"), ("+0.05E-1", "0.005"), (".5", "0.5"), ("5.", "5"), ("-000", "-0")] {
        assert_eq!(read(text).as_deref(), Some(wanted), "{text}");
    }
    for text in ["", "-", ".", "1e", "1e+", "1x", "1e2.5", "0x10"] {
        assert_eq!(read(text), None, "{text}");
    }
    assert_eq!(Decimal::parse("1e99999999999").unwrap().magnitude(), 1_000_000);
}

fn all_digits() -> DigitOptions {
    DigitOptions { precision: Precision::Fraction(0, 20), ..DigitOptions::default() }
}

#[test]
fn a_double_is_the_shortest_number_that_reads_back() {
    let of = |value: f64| Decimal::from_f64(value).map(|value| shown(&value, &all_digits()));
    assert_eq!(of(0.1).as_deref(), Some("0.1"));
    assert_eq!(of(-1.5e-7).as_deref(), Some("-0.00000015"));
    assert_eq!(of(1e21).as_deref(), Some("1000000000000000000000"));
    assert_eq!([of(f64::NAN), of(f64::INFINITY)], [None, None]);
}

#[test]
fn a_number_is_scaled_by_a_power_of_ten() {
    let value = Decimal::parse("12.5").unwrap();
    assert_eq!(shown(&value.scaled(2), &all_digits()), "1250");
    assert_eq!((value.magnitude(), value.scaled(-3).magnitude(), value.is_negative()), (1, -2, false));
    let zero = Decimal::parse("-0").unwrap();
    assert_eq!((zero.scaled(5), zero.magnitude()), (zero.clone(), 0));
    assert!(zero.is_zero() && zero.is_negative() && zero.shown(&all_digits()).is_zero());
    assert!(!value.shown(&all_digits()).is_zero());
}
