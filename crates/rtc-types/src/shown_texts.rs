//! How an error writes the text of a literal type and the name of a property, as the official compiler does.

/// The name of a symbol of the language or of the program starts so.
const SYMBOL: char = '[';
/// A private name starts so.
const PRIVATE: char = '#';

/// What takes the place of `letter`, which `next` follows, when it is not written as it is.
fn escaped(letter: char, next: Option<char>) -> Option<String> {
    let known = match letter {
        '\\' => "\\\\",
        '\t' => "\\t",
        '\u{b}' => "\\v",
        '\u{c}' => "\\f",
        '\u{8}' => "\\b",
        '\r' => "\\r",
        '\n' => "\\n",
        // With a digit after it, it would be another character.
        '\0' if next.is_some_and(|next| next.is_ascii_digit()) => "\\x00",
        '\0' => "\\0",
        '\u{1}'..='\u{1f}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
            return Some(format!("\\u{:04X}", u32::from(letter)));
        }
        _ => return None,
    };
    Some(known.to_owned())
}

/// `text` with `replace` for each of its characters that are not written as they are.
fn rewritten(text: &str, replace: impl Fn(char, Option<char>) -> Option<String>) -> String {
    let mut letters = text.chars().peekable();
    let mut shown = String::with_capacity(text.len());
    while let Some(letter) = letters.next() {
        match replace(letter, letters.peek().copied()) {
            Some(other) => shown.push_str(&other),
            None => shown.push(letter),
        }
    }
    shown
}

/// `text` between double quotes.
#[must_use]
pub fn quoted(text: &str) -> String {
    let inside =
        rewritten(text, |letter, next| if letter == '"' { Some("\\\"".to_owned()) } else { escaped(letter, next) });
    format!("\"{inside}\"")
}

/// A fixed part of a template literal type. A line that ends there ends in the error too.
pub(crate) fn in_template(text: &str) -> String {
    let replace = |letter: char, next: Option<char>| match (letter, next) {
        ('`', _) => Some("\\`".to_owned()),
        ('$', Some('{')) => Some("\\$".to_owned()),
        ('\n', _) => None,
        _ => escaped(letter, next),
    };
    let shown: Vec<String> = text.split("\r\n").map(|part| rewritten(part, replace)).collect();
    shown.join("\\r\\n")
}

/// The name of a property: one that could not be written without quotes has them.
pub(crate) fn property_name(name: &str) -> String {
    let is_word = |name: &str| {
        let mut letters = name.chars();
        letters.next().is_some_and(|first| first == '_' || first == '$' || first.is_alphabetic())
            && letters.all(|letter| matches!(letter, '_' | '$') || letter.is_alphanumeric())
    };
    let is_of_checker = name.starts_with([SYMBOL, PRIVATE]) || crate::intern::is_signature_key(name);
    if is_word(name) || is_of_checker {
        name.to_owned()
    } else if crate::is_number_name(name) {
        if name.starts_with('-') { format!("[{name}]") } else { name.to_owned() }
    } else {
        quoted(name)
    }
}

#[cfg(test)]
mod tests {
    use super::{in_template, property_name, quoted};

    #[test]
    fn a_text_has_the_escapes_of_the_official_compiler() {
        let text = "\0\u{0}1\u{7f}\u{85}\u{b}\u{c}\u{8}\t\n\r\u{2029}'\\`${x}\"é";
        assert_eq!(quoted(text), "\"\\0\\x001\u{7f}\\u0085\\v\\f\\b\\t\\n\\r\\u2029'\\\\`${x}\\\"é\"");
        assert_eq!(in_template("a\r\nb\nc`${x}$\"\\"), "a\\r\\nb\nc\\`\\${x}$\"\\\\");
    }

    #[test]
    fn a_name_has_quotes_when_it_could_not_be_written_without_them() {
        let plain = ["a", "$_1", "é", "class", "3", "1e+21", "[Symbol.iterator]", "#own"];
        assert!(plain.iter().all(|name| property_name(name) == *name));
        let others = [("-1.5", "[-1.5]"), ("a b", "\"a b\""), ("", "\"\""), ("01", "\"01\""), ("a-b", "\"a-b\"")];
        assert!(others.iter().all(|(name, shown)| property_name(name) == *shown));
    }
}
