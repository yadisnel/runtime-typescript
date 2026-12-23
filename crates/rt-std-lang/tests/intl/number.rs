//! `Intl.NumberFormat` in parts, alone and in ranges.

use rt_cldr::{BUNDLES, Bundles};
use rt_std_lang::intl::decimal::{DigitOptions, Precision};
use rt_std_lang::intl::number::{
    CurrencyDisplay, Grouping, Notation, Number, NumberFormat, NumberOptions, SignDisplay, Style, UnitDisplay, joined,
    range_text,
};

fn style(text: &str) -> Style<'_> {
    let all: Vec<&str> = text.split('/').collect();
    match all[0] {
        "decimal" => Style::Decimal,
        "percent" => Style::Percent,
        "currency" => Style::Currency {
            code: all[1],
            display: match all[2] {
                "symbol" => CurrencyDisplay::Symbol,
                "narrowSymbol" => CurrencyDisplay::NarrowSymbol,
                "code" => CurrencyDisplay::Code,
                _ => CurrencyDisplay::Name,
            },
            accounting: all[3] == "accounting",
        },
        _ => Style::Unit {
            unit: all[1],
            display: match all[2] {
                "short" => UnitDisplay::Short,
                "narrow" => UnitDisplay::Narrow,
                _ => UnitDisplay::Long,
            },
        },
    }
}

fn precision(text: &str) -> Precision {
    let all: Vec<&str> = text.split('/').collect();
    let pair = |at: usize| Some((all[at].parse::<u8>().ok()?, all[at + 1].parse::<u8>().ok()?));
    match (pair(0), pair(2), all[4]) {
        (Some(fraction), Some(significant), "morePrecision") => Precision::More { fraction, significant },
        (Some(fraction), Some(significant), _) => Precision::Less { fraction, significant },
        (Some((least, most)), None, _) => Precision::Fraction(least, most),
        (None, digits, _) => digits.map(|(least, most)| Precision::Significant(least, most)).unwrap(),
    }
}

fn options<'o>(all: &[&'o str]) -> NumberOptions<'o> {
    NumberOptions {
        numbering: all[1],
        style: style(all[2]),
        notation: match all[3] {
            "standard" => Notation::Standard,
            "scientific" => Notation::Scientific,
            "engineering" => Notation::Engineering,
            name => Notation::Compact { long: name == "compact-long" },
        },
        digits: DigitOptions { precision: precision(all[4]), ..DigitOptions::default() },
        grouping: match all[5] {
            "auto" => Grouping::Auto,
            "always" => Grouping::Always,
            "min2" => Grouping::Min2,
            _ => Grouping::Never,
        },
        sign: match all[6] {
            "auto" => SignDisplay::Auto,
            "always" => SignDisplay::Always,
            "never" => SignDisplay::Never,
            "exceptZero" => SignDisplay::ExceptZero,
            _ => SignDisplay::Negative,
        },
    }
}

fn number(text: &str) -> Number {
    Number::from(text.replace("Infinity", "inf").parse::<f64>().unwrap())
}

#[test]
fn the_parts_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let recorded = include_str!("numbers.tsv").to_owned();
    let mut wrong = Vec::new();
    for line in recorded.lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let format = NumberFormat::new(&bundles, &all[0].replace('-', "_"), &options(&all));
        let given: Vec<String> = if all[8] == "none" {
            format.parts(&number(all[7])).iter().map(|part| format!("{}={}", part.kind.name(), part.text)).collect()
        } else {
            let parts = format.range_parts(&number(all[7]), &number(all[8]));
            parts.iter().map(|(of, part)| format!("{}:{}={}", of.name(), part.kind.name(), part.text)).collect()
        };
        let given = given.join("|");
        if given != all[9] {
            wrong.push(format!("{line}\n    gives {given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_text_is_that_of_the_parts() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let all = ["es", "latn", "currency/EUR/symbol/standard", "standard", "2/2///auto", "auto", "auto"];
    let format = NumberFormat::new(&bundles, "es", &options(&all));
    assert_eq!(joined(&format.parts(&number("1234.5"))), "1234,50\u{a0}€");
    assert_eq!(range_text(&format.range_parts(&number("3"), &number("5"))), "3,00-5,00\u{a0}€");
}
