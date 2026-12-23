//! The patterns of CLDR (`¤#,##0.00;(¤#,##0.00)`) and what they put around the digits of a number.

use rt_cldr::Bundles;

use super::symbols::Symbols;
use super::{Around, CurrencyDisplay, NumberOptions, Part, PartKind, Sign, Style, unit};

/// A pattern: the text around its digits, and the sizes of its groups.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Pattern {
    positive: [String; 2],
    /// What a negative number has, if it is not the same with a minus sign before.
    negative: Option<[String; 2]>,
    /// The digits of the first group from the right and those of the others; 0 without groups.
    pub(super) groups: (usize, usize),
    /// Whether its text says the power of ten of a compact number.
    compact: bool,
    /// Whether it says the number itself, and no digits are written.
    pub(super) without_digits: bool,
}

/// The characters of the digits of a pattern.
const DIGITS: [char; 6] = ['#', '0', ',', '.', '@', 'E'];

impl Pattern {
    pub(super) fn parse(text: &str) -> Pattern {
        let (positive, negative) = match text.split_once(';') {
            Some((positive, negative)) => (positive, Some(negative)),
            None => (text, None),
        };
        let (positive, digits) = affixes(positive);
        let integer = digits.split('.').next().unwrap_or("");
        let mut groups = integer.rsplit(',');
        let first = if integer.contains(',') { groups.next().map_or(0, str::len) } else { 0 };
        let others = if integer.matches(',').count() > 1 { groups.next().map_or(first, str::len) } else { first };
        Pattern {
            positive,
            negative: negative.map(|text| affixes(text).0),
            groups: (first, others),
            compact: false,
            without_digits: digits.is_empty(),
        }
    }

    /// The same pattern with its text as the suffix of a compact number.
    pub(super) fn of_compact(self) -> Pattern {
        Pattern { compact: true, ..self }
    }

    /// How many digits it has: 2 of `00K`.
    pub(super) fn zeros(text: &str) -> usize {
        affixes(text).1.len()
    }
}

/// What is before and after the digits of a pattern, and the digits. Text between `'` is not read as digits.
fn affixes(text: &str) -> ([String; 2], &str) {
    let mut quoted = false;
    let is_digit = |c: char| {
        quoted ^= c == '\'';
        !quoted && DIGITS.contains(&c)
    };
    let start = text.find(is_digit).unwrap_or(text.len());
    let end = text[start..].find(|c| !DIGITS.contains(&c)).map_or(text.len(), |at| start + at);
    ([text[..start].to_owned(), text[end..].to_owned()], &text[start..end])
}

/// What the signs of the patterns of a formatter stand for.
#[derive(Clone, Debug)]
pub(super) struct Affixes {
    /// The symbol of the currency.
    currency: String,
    /// The kind of `%`: a unit in the style `unit`.
    percent: PartKind,
}

/// What separates a currency from the digits next to it when the letters of both would touch (`currencySpacing`).
const SPACING: &str = "\u{a0}";
/// The zero of `hanidec`, whose figures are letters and not digits for that rule.
const HAN_ZERO: char = '〇';

impl Affixes {
    pub(super) fn new(bundles: &Bundles<'_>, locale: &str, options: &NumberOptions<'_>) -> Affixes {
        let currency = match options.style {
            Style::Currency { code, display, .. } => symbol(bundles, locale, code, display),
            _ => String::new(),
        };
        let percent = if matches!(options.style, Style::Unit { .. }) { PartKind::Unit } else { PartKind::PercentSign };
        Affixes { currency, percent }
    }

    /// What goes around the digits.
    pub(super) fn around(&self, pattern: &Pattern, sign: Sign, approximately: bool, symbols: &Symbols<'_>) -> Around {
        let written = Signs { sign, approximately };
        // A pattern for negative numbers with a minus sign says where the plus sign goes too.
        let negative = pattern.negative.as_ref().filter(|[before, after]| {
            let has_minus = before.contains('-') || after.contains('-');
            sign == Sign::Minus || (has_minus && (sign == Sign::Plus || approximately))
        });
        let mut around = Around::default();
        let [before, after] = negative.unwrap_or(&pattern.positive);
        if negative.is_none() {
            written.write(symbols, &mut around.before);
        }
        self.write((before, pattern.compact), &written, symbols, &mut around.before);
        self.write((after, pattern.compact), &written, symbols, &mut around.after);
        around
    }

    fn write(&self, (text, compact): (&str, bool), signs: &Signs, symbols: &Symbols<'_>, parts: &mut Vec<Part>) {
        let kind = if compact { PartKind::Compact } else { PartKind::Literal };
        let mut quoted = false;
        let mut literal = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                // Two are one that is written.
                if chars.next_if_eq(&'\'').is_some() {
                    literal.push(c);
                } else {
                    quoted = !quoted;
                }
                continue;
            }
            if quoted || !['¤', '%', '-'].contains(&c) {
                literal.push(c);
                continue;
            }
            parts.extend(unit::spaced(&std::mem::take(&mut literal), kind));
            match c {
                '¤' => parts.extend(unit::spaced(&self.currency, PartKind::Currency)),
                '%' => parts.extend(unit::spaced(symbols.percent, self.percent)),
                _ => signs.write(symbols, parts),
            }
        }
        parts.extend(unit::spaced(&literal, kind));
        parts.retain(|part| !part.text.is_empty());
    }

    /// `around` with a space between the currency and `inside` if letters of the currency would touch digits.
    pub(super) fn spaced<'p>(&self, around: &Around, mut inside: impl DoubleEndedIterator<Item = &'p Part>) -> Around {
        let first = inside.next();
        let last = inside.next_back().or(first);
        let is_digit = |c: Option<char>| c.is_some_and(|c| c.is_numeric() && c != HAN_ZERO);
        let is_letter = |c: Option<char>| c.is_some_and(|c| !is_symbol(c) && !c.is_whitespace());
        let touches = |part: Option<&Part>| part.is_some_and(|part| part.kind == PartKind::Currency);
        let mut spaced = around.clone();
        if touches(around.before.last())
            && is_letter(self.currency.chars().next_back())
            && is_digit(first.and_then(|part| part.text.chars().next()))
        {
            spaced.before.push(Part::new(PartKind::Literal, SPACING));
        }
        if touches(around.after.first())
            && is_letter(self.currency.chars().next())
            && is_digit(last.and_then(|part| part.text.chars().next_back()))
        {
            spaced.after.insert(0, Part::new(PartKind::Literal, SPACING));
        }
        spaced
    }

    /// `digits` in what goes around them.
    pub(super) fn wrap(&self, around: &Around, digits: Vec<Part>) -> Vec<Part> {
        self.spaced(around, digits.iter()).wrap(digits)
    }
}

/// The signs of a number.
struct Signs {
    sign: Sign,
    approximately: bool,
}

impl Signs {
    fn write(&self, symbols: &Symbols<'_>, parts: &mut Vec<Part>) {
        if self.approximately {
            parts.extend(unit::spaced(symbols.approximately, PartKind::ApproximatelySign));
        }
        match self.sign {
            Sign::None => {}
            Sign::Minus => parts.extend(unit::spaced(symbols.minus, PartKind::MinusSign)),
            Sign::Plus => parts.extend(unit::spaced(symbols.plus, PartKind::PlusSign)),
        }
    }
}

/// Whether a character is of the category S of Unicode, among those that symbols of currencies have.
fn is_symbol(c: char) -> bool {
    matches!(c, '$' | '¢'..='¥' | '֏' | '؋' | '߾' | '߿' | '৲' | '৳' | '৻' | '૱' | '௹' | '฿' | '៛' | '₠'..='⃀' | '﷼' | '﹩' | '＄' | '￠' | '￡' | '￥' | '￦')
}

fn symbol(bundles: &Bundles<'_>, locale: &str, code: &str, display: CurrencyDisplay) -> String {
    let names = bundles.open("curr", locale);
    let symbol = || names.str(&format!("Currencies/{code}/0"));
    let found = match display {
        CurrencyDisplay::Code | CurrencyDisplay::Name => None,
        CurrencyDisplay::NarrowSymbol => names.str(&format!("Currencies%narrow/{code}")).or_else(symbol),
        CurrencyDisplay::Symbol => symbol(),
    };
    found.unwrap_or(code).to_owned()
}

/// Whether the pattern of the style has the symbol of a currency.
pub(super) fn has_symbol(options: &NumberOptions<'_>) -> bool {
    matches!(options.style, Style::Currency { display, .. } if display != CurrencyDisplay::Name)
        && !unit::is_percent_sign(options)
}
