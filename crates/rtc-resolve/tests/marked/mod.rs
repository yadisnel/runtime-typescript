//! The marks of the files in the text of a router.

/// How many digits a mark has.
const DIGITS: usize = 12;

fn is_mark(text: &str) -> bool {
    text.len() == DIGITS && text.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

/// The marks of `text`, in order.
pub fn marks(text: &str) -> Vec<&str> {
    text.split('"').filter(|part| is_mark(part)).collect()
}

/// `text` with a letter for each different mark: `A` for the first one.
pub fn lettered(text: &str) -> String {
    let mut known: Vec<&str> = Vec::new();
    for mark in marks(text) {
        if !known.contains(&mark) {
            known.push(mark);
        }
    }
    known.iter().zip('A'..='Z').fold(text.to_owned(), |text, (mark, letter)| text.replace(mark, &letter.to_string()))
}
