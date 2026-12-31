//! The code of a file without its comments, for what looks for names in the text of a program.

use std::ops::Range;

use rtc_syntax::parse::parse_file;

use crate::{File, kind_of};

/// What may be a comment of `text`: all that follows each `//` or `/*`, which may also be in a string, a template or a
/// pattern. Every comment is in it.
pub(crate) fn possible(text: &str) -> Vec<Range<usize>> {
    let end = |at: usize| {
        let rest = &text[at..];
        if rest.starts_with("//") {
            return Some(at + rest.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(rest.len()));
        }
        let inside = rest.strip_prefix("/*")?;
        Some(inside.find("*/").map_or(text.len(), |length| at + 2 + length + 2))
    };
    text.match_indices('/').filter_map(|(at, _)| Some(at..end(at)?)).collect()
}

/// The comments of `file`, in their order.
pub(crate) fn of(file: &File<'_>) -> Vec<Range<usize>> {
    let comments = parse_file(file.text.as_bytes(), kind_of(file)).comments;
    comments.iter().map(|comment| comment.start as usize..comment.end as usize).collect()
}

/// Whether `is_in` says yes of the text of `file` without its comments. The file is read for them only when what may be
/// one matters.
pub(crate) fn is_in_code(file: &File<'_>, is_in: impl Fn(&str) -> bool) -> bool {
    is_in(file.text) && (is_in(&without(file.text, &possible(file.text))) || is_in(&without(file.text, &of(file))))
}

/// `text` with a space in the place of each of `ranges`, which go by where they start and may be one inside another.
pub(crate) fn without(text: &str, ranges: &[Range<usize>]) -> String {
    let mut code = String::with_capacity(text.len());
    let mut done = 0;
    for range in ranges {
        if range.start > done {
            code.push_str(&text[done..range.start]);
        }
        if range.end > done {
            code.push(' ');
            done = range.end;
        }
    }
    code.push_str(&text[done..]);
    code
}

#[cfg(test)]
mod tests {
    use super::{of, possible, without};
    use crate::File;

    fn code(text: &str) -> (String, String) {
        (without(text, &of(&File { name: "main.ts", text })), without(text, &possible(text)))
    }

    #[test]
    fn a_comment_leaves_a_space_in_its_place() {
        let text = "const a = 1; // one\nconst b /* two\nlines */ = 2;\n";
        let expected = "const a = 1;  \nconst b   = 2;\n".to_owned();
        assert_eq!(code(text), (expected.clone(), expected));
    }

    #[test]
    fn what_a_text_or_a_pattern_has_is_no_comment() {
        let text = "const a = \"http://a.b\"; const b = `/* ${a} */`; const c = /[/*]/;\n";
        assert_eq!(code(text).0, text);
        assert_eq!(code(text).1, "const a = \"http:  ");
    }

    #[test]
    fn a_comment_that_starts_inside_another_possible_one_is_whole() {
        let text = "f(\"//\"); /* one\ntwo */ g();\n";
        assert_eq!(code(text), ("f(\"//\");   g();\n".to_owned(), "f(\"   g();\n".to_owned()));
    }
}
