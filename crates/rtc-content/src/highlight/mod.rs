//! The colours of the code (069 FR-004): the `TextMate` grammars of Visual Studio Code say what each part of a text is,
//! and each part gets a class.

mod classes;
mod parts;
mod pattern;
mod rules;
mod theme;
mod tokens;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

use rt_json_core::{Value, parse};

use rules::Rules;
use tokens::{Reader, Scopes};

/// A grammar: its scope, its text, and the text once it is read.
struct Grammar {
    scope: &'static str,
    text: &'static [u8],
    read: OnceLock<Option<Value>>,
}

macro_rules! grammars {
    ($($scope:literal $file:literal),* $(,)?) => {
        [$(Grammar {
            scope: $scope,
            text: include_bytes!(concat!("../../grammars/", $file, ".json")),
            read: OnceLock::new(),
        }),*]
    };
}

static GRAMMARS: [Grammar; 23] = grammars![
    "source.c" "c",
    "source.cs" "csharp",
    "source.css" "css",
    "source.diff" "diff",
    "source.dockerfile" "docker",
    "source.dotenv" "dotenv",
    "source.go" "go",
    "text.html.basic" "html",
    "source.ini" "ini",
    "source.java" "java",
    "source.json" "json",
    "source.json.comments" "jsonc",
    "source.python" "python",
    "source.regexp.python" "python-regexp",
    "source.rust" "rust",
    "source.shell" "shell",
    "source.sql" "sql",
    "source.ts" "typescript",
    "source.tsx" "tsx",
    "text.xml" "xml",
    "source.yaml" "yaml",
    "source.yaml.1.2" "yaml-1.2",
    "source.yaml.embedded" "yaml-embedded",
];

/// The grammar of each language, by the names that the fence of a block of code may have.
const LANGUAGES: [(&str, &str); 40] = [
    ("bash", "source.shell"),
    ("c", "source.c"),
    ("cs", "source.cs"),
    ("csharp", "source.cs"),
    ("css", "source.css"),
    ("diff", "source.diff"),
    ("docker", "source.dockerfile"),
    ("dockerfile", "source.dockerfile"),
    ("dotenv", "source.dotenv"),
    ("env", "source.dotenv"),
    ("go", "source.go"),
    ("h", "source.c"),
    ("htm", "text.html.basic"),
    ("html", "text.html.basic"),
    ("ini", "source.ini"),
    ("java", "source.java"),
    ("javascript", "source.tsx"),
    ("js", "source.tsx"),
    ("json", "source.json"),
    ("jsonc", "source.json.comments"),
    ("jsx", "source.tsx"),
    ("mjs", "source.tsx"),
    ("mts", "source.ts"),
    ("patch", "source.diff"),
    ("py", "source.python"),
    ("python", "source.python"),
    ("rs", "source.rust"),
    ("rust", "source.rust"),
    ("sh", "source.shell"),
    ("shell", "source.shell"),
    ("shellscript", "source.shell"),
    ("sql", "source.sql"),
    ("svg", "text.xml"),
    ("ts", "source.ts"),
    ("tsx", "source.tsx"),
    ("typescript", "source.ts"),
    ("xml", "text.xml"),
    ("yaml", "source.yaml"),
    ("yml", "source.yaml"),
    ("zsh", "source.shell"),
];

/// A part of a text with the class of what it is; the class is empty for a part without a colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Its bytes in the text.
    pub range: Range<usize>,
    /// Its class.
    pub class: &'static str,
}

/// The grammar with a scope. That of the code of HTML is the one of TSX, which has all of JavaScript.
fn grammar(scope: &str) -> Option<&'static Value> {
    let scope = if scope == "source.js" { "source.tsx" } else { scope };
    let grammar = GRAMMARS.iter().find(|grammar| grammar.scope == scope)?;
    grammar.read.get_or_init(|| parse(grammar.text).ok()).as_ref()
}

thread_local! {
    /// The readers that this thread has made: most of the time of a text goes in making its expressions.
    static READERS: RefCell<HashMap<&'static str, Reader<'static>>> = RefCell::default();
}

/// Reads each line of `text` with the grammar of a language, whose name may have capital letters. `each` gets the bytes
/// of each part and its scopes. False when the language has no grammar.
fn read(language: &str, text: &str, mut each: impl FnMut(Range<usize>, Option<&Scopes>)) -> bool {
    let known = LANGUAGES.iter().find(|(name, _)| name.eq_ignore_ascii_case(language));
    let Some((scope, base)) = known.and_then(|(_, scope)| Some((*scope, grammar(scope)?))) else { return false };
    READERS.with_borrow_mut(|readers| {
        let reader = readers.entry(scope).or_insert_with(|| Reader::new(Rules::new(base, grammar), scope));
        reader.restart();
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            // The expressions of the grammars ask for the end of the line.
            let whole = if line.ends_with('\n') { line.to_owned() } else { format!("{line}\n") };
            for token in reader.line(&whole) {
                let end = token.range.end.min(line.len());
                if token.range.start < end {
                    each(start + token.range.start..start + end, token.scopes.as_deref());
                }
            }
            start += line.len();
        }
    });
    true
}

/// The parts of a text of a language, which is the first word of the fence of its block; nothing when that language has
/// no grammar.
///
/// ```
/// use rtc_content::highlight::{Piece, pieces};
///
/// let found = pieces("ts", "let a").unwrap();
/// assert_eq!(found[0], Piece { range: 0..3, class: "hl-keyword" });
/// assert_eq!(pieces("klingon", "a"), None);
/// ```
#[must_use]
pub fn pieces(language: &str, text: &str) -> Option<Vec<Piece>> {
    let mut out: Vec<Piece> = Vec::new();
    let is_known = read(language, text, |range, scopes| {
        let class = theme::class(scopes);
        match out.last_mut() {
            Some(last) if last.class == class => last.range.end = range.end,
            _ => out.push(Piece { range, class }),
        }
    });
    is_known.then_some(out)
}

/// The parts of a text with their scopes, the outermost first, as the grammars name them.
#[must_use]
pub fn scopes(language: &str, text: &str) -> Option<Vec<(Range<usize>, Vec<String>)>> {
    let mut out = Vec::new();
    let is_known = read(language, text, |range, scopes| {
        let mut names: Vec<String> = std::iter::successors(scopes, |scopes| scopes.outer.as_deref())
            .map(|scopes| scopes.name.to_string())
            .collect();
        names.reverse();
        out.push((range, names));
    });
    is_known.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::pattern::{Pattern, Place};
    use super::{GRAMMARS, LANGUAGES, Value, grammar};

    /// Every expression of a grammar.
    fn sources<'g>(value: &'g Value, out: &mut Vec<&'g str>) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| sources(item, out)),
            Value::Object(object) => {
                for (key, value) in object.iter() {
                    match value.as_str() {
                        Some(source) if ["match", "begin", "end", "while"].contains(&key) => out.push(source),
                        _ => sources(value, out),
                    }
                }
            }
            _ => {}
        }
    }

    #[test]
    fn every_expression_of_the_grammars_is_ready() {
        let mut wrong = Vec::new();
        for known in &GRAMMARS {
            let mut found = Vec::new();
            sources(grammar(known.scope).expect("a grammar"), &mut found);
            assert!(!found.is_empty(), "{}", known.scope);
            for source in found {
                for is_ascii in [true, false] {
                    let place = Place { is_ascii, is_first: true, is_anchor: true };
                    if let Err(error) = Pattern::new(source, place) {
                        wrong.push(format!("{}: {source}\n    {}", known.scope, &error[..error.len().min(300)]));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} are wrong\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn every_language_has_its_grammar() {
        for (name, scope) in LANGUAGES {
            assert!(grammar(scope).is_some(), "{name}");
        }
        assert!(LANGUAGES.is_sorted());
    }
}
