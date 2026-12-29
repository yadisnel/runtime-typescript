//! The words and the signs of a statement, without its comments.

/// The names between quotes keep them, so `"left"` is not the word `left`.
#[must_use]
pub fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '\'' | '"' | '`' => quoted(rest, first),
            '[' => rest.find(']').map_or(rest.len(), |end| end + 1),
            '-' if rest.starts_with("--") => rest.find('\n').unwrap_or(rest.len()),
            '/' if rest.starts_with("/*") => rest[2..].find("*/").map_or(rest.len(), |end| end + 4),
            c if is_of_name(c) => rest.find(|c| !is_of_name(c)).unwrap_or(rest.len()),
            c => c.len_utf8(),
        };
        let (word, after) = rest.split_at(length);
        if !word.starts_with("--") && !word.starts_with("/*") {
            out.push(word);
        }
        rest = after.trim_start();
    }
    out
}

/// The length of the text between two `quote` that `text` starts with. Two of them inside are one of its characters.
fn quoted(text: &str, quote: char) -> usize {
    let mut at = 1;
    while let Some(end) = text[at..].find(quote) {
        at += end + 1;
        if !text[at..].starts_with(quote) {
            return at;
        }
        at += 1;
    }
    text.len()
}

fn is_of_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The name that a word writes, without its quotes.
#[must_use]
pub fn name_in(word: &str) -> String {
    let inside = |word: &str| word[1..word.len() - 1].to_owned();
    match word.chars().next() {
        Some(quote @ ('"' | '`')) if word.len() > 1 => {
            inside(word).replace(&format!("{quote}{quote}"), &quote.to_string())
        }
        Some('[') if word.len() > 1 => inside(word),
        _ => word.to_owned(),
    }
}

/// `name` between quotes, for a statement.
#[must_use]
pub fn quoted_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::{name_in, words};

    #[test]
    fn the_words_have_no_comments() {
        let text = "select a.\"b \"\"c\", 'it''s -- x' -- one\n/* two */ from [my t]";
        let expected = ["select", "a", ".", "\"b \"\"c\"", ",", "'it''s -- x'", "from", "[my t]"];
        assert_eq!(words(text), expected);
        assert_eq!(words("'open"), ["'open"]);
        assert_eq!(words("/*/ x */ y"), ["y"]);
    }

    #[test]
    fn a_name_has_no_quotes() {
        for (word, name) in [("a", "a"), ("\"b \"\"c\"", "b \"c"), ("`d`", "d"), ("[my t]", "my t")] {
            assert_eq!(name_in(word), name);
        }
    }
}
