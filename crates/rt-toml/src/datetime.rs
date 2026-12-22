//! Dates and times (TOML 1.1, "Offset Date-Time" to "Local Time"): whether a date-time exists. The value keeps the
//! text of the document.

/// Whether `text` is a date, a time, or both, with an offset only when it has both, each number in its range.
pub(crate) fn is_valid(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.get(2) == Some(&b':') {
        return time(bytes) == Some(bytes.len());
    }
    if !date(bytes) {
        return false;
    }
    let Some((separator, rest)) = bytes[DATE..].split_first() else {
        return true;
    };
    if !matches!(separator, b'T' | b't' | b' ') {
        return false;
    }
    time(rest).is_some_and(|end| rest.len() == end || offset(&rest[end..]))
}

/// The length of `YYYY-MM-DD`.
const DATE: usize = 10;

/// The number two or four digits write.
fn number(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0, |n, d| {
        d.is_ascii_digit().then(|| n * 10 + u32::from(d - b'0'))
    })
}

fn date(bytes: &[u8]) -> bool {
    let (Some(b"-"), Some(b"-")) = (bytes.get(4..5), bytes.get(7..8)) else {
        return false;
    };
    let part = |from: usize, to: usize| bytes.get(from..to).and_then(number);
    let (Some(year), Some(month), Some(day)) = (part(0, 4), part(5, 7), part(8, DATE)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1..=days).contains(&day)
}

/// Reads `HH:MM`, and `:SS` with a fraction when they follow; gives where it ends.
fn time(bytes: &[u8]) -> Option<usize> {
    let part = |from: usize| bytes.get(from..from + 2).and_then(number);
    let (hour, minute) = (part(0)?, part(3)?);
    if bytes[2] != b':' || hour > 23 || minute > 59 {
        return None;
    }
    if bytes.get(5) != Some(&b':') {
        return Some(5);
    }
    // A minute may have a leap second.
    if part(6)? > 60 {
        return None;
    }
    if bytes.get(8) != Some(&b'.') {
        return Some(8);
    }
    let digits = bytes[9..].iter().take_while(|b| b.is_ascii_digit()).count();
    (digits > 0).then_some(9 + digits)
}

/// `Z`, or `+HH:MM`.
fn offset(bytes: &[u8]) -> bool {
    match bytes {
        b"Z" | b"z" => true,
        [b'+' | b'-', rest @ ..] => rest.len() == 5 && time(rest) == Some(5),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_valid;

    #[test]
    fn dates_and_times_that_exist() {
        for text in [
            "1979-05-27T07:32:00Z",
            "1979-05-27 07:32:00.999-07:00",
            "1979-05-27t07:32z",
            "1979-05-27T07:32:60",
            "2000-02-29",
            "2024-02-29",
            "07:32",
            "07:32:00.5",
        ] {
            assert!(is_valid(text), "{text}");
        }
    }

    #[test]
    fn dates_and_times_that_do_not() {
        for text in [
            "2023-02-29",
            "1900-02-29",
            "2023-13-01",
            "2023-00-01",
            "2023-04-31",
            "2023-01-00",
            "2023-1-01",
            "20x3-01-01",
            "24:00",
            "23:60",
            "23:59:61",
            "23:59:00.",
            "23.59",
            "7:32",
            "07:32Z",
            "07:3x",
            "07:32:0",
            "2023-01-01T",
            "2023-01-01x07:32",
            "2023-01-01T07:32+24:00",
            "2023-01-01T07:32+0700",
            "2023-01-01T07:32x",
            "2023-01-01T07:32:00+07:00:00",
            "",
        ] {
            assert!(!is_valid(text), "{text}");
        }
    }
}
