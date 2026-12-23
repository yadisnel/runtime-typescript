//! The numbers of a date that no digits from 0 to 9 write: those of the Hebrew letters and those of the days of China.

/// How a field writes its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Numerals {
    /// Ten digits.
    Digits(Vec<char>),
    Hebrew,
    /// `hanidays`: the first ten days have a sign before.
    ChineseDays,
    /// `jpanyear`: the first year of an era has a name.
    JapaneseYear,
}

const CHINESE: [char; 11] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九', '十'];
const FIRST_YEAR: &str = "元";

const UNITS: [&str; 10] = ["", "א", "ב", "ג", "ד", "ה", "ו", "ז", "ח", "ט"];
const TENS: [&str; 10] = ["", "י", "כ", "ל", "מ", "נ", "ס", "ע", "פ", "צ"];
const HUNDREDS: [&str; 10] = ["", "ק", "ר", "ש", "ת", "תק", "תר", "תש", "תת", "תתק"];
const GERESH: char = '׳';
const GERSHAYIM: char = '״';
/// The thousand of the years of today, which nobody writes.
const TODAY: usize = 5;

impl Numerals {
    pub(super) fn write(&self, number: usize) -> String {
        match self {
            Numerals::Digits(digits) => {
                number.to_string().bytes().filter_map(|digit| digits.get(usize::from(digit - b'0'))).collect()
            }
            Numerals::Hebrew => hebrew(number),
            Numerals::ChineseDays => chinese_day(number),
            Numerals::JapaneseYear if number == 1 => FIRST_YEAR.to_owned(),
            Numerals::JapaneseYear => number.to_string(),
        }
    }
}

fn chinese_day(day: usize) -> String {
    let (ten, unit) = (CHINESE[10], CHINESE[day % 10]);
    match day {
        1..=10 => format!("初{}", CHINESE[day]),
        11..=19 => format!("{ten}{unit}"),
        21..=29 => format!("廿{unit}"),
        20 | 30 => format!("{}{ten}", CHINESE[day / 10]),
        _ => day.to_string(),
    }
}

/// The letters of a number under 1000. Some change their order not to write a word of bad omen.
fn letters(number: usize) -> String {
    let (hundreds, rest) = (HUNDREDS[number / 100], number % 100);
    let last = match (number, rest) {
        (_, 15) => "טו".to_owned(),
        (_, 16) => "טז".to_owned(),
        (298 | 698, _) => "חצ".to_owned(),
        (304, _) => return "דש".to_owned(),
        (344 | 744, _) => "דמ".to_owned(),
        (_, 80) if number > 100 => "ף".to_owned(),
        _ => TENS[rest / 10].to_owned() + UNITS[rest % 10],
    };
    hundreds.to_owned() + &last
}

/// The letters with the mark that says they are a number.
fn marked(number: usize) -> String {
    let mut text = letters(number);
    match text.char_indices().nth_back(0) {
        Some((0, _)) => text.push(GERESH),
        Some((last, _)) => text.insert(last, GERSHAYIM),
        None => {}
    }
    text
}

fn hebrew(number: usize) -> String {
    match (number / 1000, number % 1000) {
        (0, 0) => "אפס".to_owned(),
        (0 | TODAY, rest) if rest > 0 => marked(rest),
        (1, 0) => "אלף".to_owned(),
        (2, 0) => "אלפיים".to_owned(),
        (thousands @ 0..1000, 0) => format!("{} אלפים", marked(thousands)),
        (thousands @ 0..1000, rest) => marked(thousands) + &marked(rest),
        _ => number.to_string(),
    }
}
