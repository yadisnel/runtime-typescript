//! The form of the records: lists between parentheses, words and texts between quotes.

use std::iter::Peekable;
use std::str::Chars;

/// A part of a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tree {
    Word(String),
    Text(String),
    List(Vec<Self>),
}

impl Tree {
    /// The name of a list and the rest of it: `(doc "…")` is `doc` and the text.
    pub(crate) fn named(&self) -> Option<(&str, &[Self])> {
        let Self::List(parts) = self else { return None };
        match parts.split_first()? {
            (Self::Word(name), rest) => Some((name, rest)),
            _ => None,
        }
    }

    pub(crate) fn word(&self) -> Option<&str> {
        if let Self::Word(word) = self { Some(word) } else { None }
    }
}

/// Reads a line; none when it is no record.
pub(crate) fn parse(line: &str) -> Option<Tree> {
    let mut chars = line.trim().chars().peekable();
    let tree = part(&mut chars)?;
    chars.next().is_none().then_some(tree)
}

fn part(chars: &mut Peekable<Chars<'_>>) -> Option<Tree> {
    match chars.next()? {
        '(' => {
            let mut parts = Vec::new();
            loop {
                while chars.next_if_eq(&' ').is_some() {}
                if chars.next_if_eq(&')').is_some() {
                    return Some(Tree::List(parts));
                }
                parts.push(part(chars)?);
            }
        }
        '"' => {
            let mut text = String::new();
            loop {
                match chars.next()? {
                    '"' => return Some(Tree::Text(text)),
                    '\\' => {
                        let escaped = chars.next()?;
                        text.push(if escaped == 'n' { '\n' } else { escaped });
                    }
                    c => text.push(c),
                }
            }
        }
        ')' | ' ' => None,
        first => {
            let mut word = String::from(first);
            while let Some(c) = chars.next_if(|c| !matches!(c, '(' | ')' | ' ' | '"')) {
                word.push(c);
            }
            Some(Tree::Word(word))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Tree, parse};

    #[test]
    fn a_record_is_lists_words_and_texts() {
        let word = |word: &str| Tree::Word(word.to_owned());
        let text = Tree::Text("a \"b\"\n\\n".to_owned());
        let list = Tree::List(vec![word("list"), word("u8")]);
        assert_eq!(parse("(doc (list u8) \"a \\\"b\\\"\\n\\\\n\")"), Some(Tree::List(vec![word("doc"), list, text])));
        for wrong in ["", "(", ")", "(a", "\"a", "a b", "(a) (b)"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
