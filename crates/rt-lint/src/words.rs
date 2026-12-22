//! Words: those of a name of the program, and those of a comment.

/// The words of a name in lower case: `unitPrice`, `UNIT_PRICE` and `unit-price` are `unit` and `price`.
#[must_use]
pub fn of_name(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut start = true;
    let mut chars = name.chars().peekable();
    let mut before_lower = false;
    while let Some(c) = chars.next() {
        if !c.is_alphanumeric() {
            start = true;
            continue;
        }
        // A capital after a small letter starts a word, and so does the last one of a run: `DBPassword`.
        let next_lower = chars.peek().is_some_and(|next| next.is_lowercase());
        if start || (c.is_uppercase() && (before_lower || next_lower)) {
            out.push(String::new());
        }
        start = false;
        before_lower = !c.is_uppercase();
        if let Some(word) = out.last_mut() {
            word.extend(c.to_lowercase());
        }
    }
    out
}

/// The words of a text, each with the byte where it starts.
#[must_use]
pub fn of_text(text: &str) -> Vec<(usize, &str)> {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
    let mut out = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (start, part(c)) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                out.push((from, &text[from..at]));
                start = None;
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{of_name, of_text};

    #[test]
    fn the_words_of_a_name_are_found_in_each_style() {
        for name in ["unitPrice", "UNIT_PRICE", "unit-price", "UnitPrice", "#unitPrice"] {
            assert_eq!(of_name(name), ["unit", "price"], "{name}");
        }
        assert_eq!(of_name("DBPassword"), ["db", "password"]);
        assert_eq!(of_name("i"), ["i"]);
        assert_eq!(of_name("url2Key"), ["url2", "key"]);
        assert_eq!(of_name("_"), Vec::<String>::new());
    }

    #[test]
    fn the_words_of_a_text_keep_their_place() {
        assert_eq!(of_text("* it's ñu, a_b"), [(2, "it's"), (7, "ñu"), (12, "a_b")]);
    }
}
