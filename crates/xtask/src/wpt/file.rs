//! A `.any.js` file of the Web Platform Tests in statements, and the module of rt with some of its tests. A test is a
//! statement of the top level that calls `test`, `promise_test` or `async_test`, or a function that calls them; a
//! module has the tests asked for and the declarations that they use. The rewrite looks at tokens: `var` is `let`, `==`
//! is `===`, a class of errors goes by its name, an address without a scheme is that of a page, and a variable without a value that takes its type from the caller is
//! `later<T>()`, whose uses have `!`. A test that needs more is left out by the checkers.

use std::collections::BTreeSet;

use crate::judge::Types;
use crate::test262::rewrite::{ERROR_CLASSES, Token, closing, is_declared, replaced, tokens, with_types};

/// The functions that define a test.
const TESTS: [&str; 5] = ["async_test", "promise_test", "test", "test_blob", "test_blob_binary"];

/// The page of the suite that the tests are in.
const PAGE: &str = "https://web-platform.test/";

/// A statement of the top level.
#[derive(Clone, Debug)]
struct Statement {
    text: String,
    /// The names it declares.
    names: Vec<String>,
    words: BTreeSet<String>,
    /// Its first word.
    first: String,
}

/// A file with its scripts.
#[derive(Clone, Debug)]
pub struct File {
    /// Its path without the extension.
    pub name: String,
    statements: Vec<Statement>,
    /// How many of the statements are of the scripts, which come first.
    of_scripts: usize,
    /// Which statements are tests.
    tests: Vec<usize>,
}

/// The scripts that `text` asks for in its lines `// META: script=<path>`.
#[must_use]
pub fn scripts(text: &str) -> Vec<&str> {
    text.lines().filter_map(|line| line.trim().strip_prefix("// META: script=")).map(str::trim).collect()
}

/// Whether `token` starts a statement after `last`: it is the first one of its line and what comes before has ended.
fn starts(text: &str, last: Option<&Token<'_>>, token: &Token<'_>) -> bool {
    let Some(last) = last else { return true };
    let is_first = token.start == 0 || text[..token.start].ends_with('\n');
    let continues = matches!(token.text, "else" | "catch" | "finally" | "." | "," | "+" | "?" | ":" | ")" | "}" | "=");
    is_first && !continues && (matches!(last.text, ";" | "}" | ")") || last.text.starts_with(['"', '\'']))
}

/// The names that the tokens of a statement declare.
fn declared(tokens: &[Token<'_>]) -> Vec<String> {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let first = usize::from(word(0) == "async");
    match word(first) {
        "function" => vec![word(first + 1 + usize::from(word(first + 1) == "*")).to_owned()],
        "class" => vec![word(1).to_owned()],
        "const" | "let" | "var" => {
            let names = tokens[1..].iter().take_while(|token| !matches!(token.text, "=" | ";"));
            names.filter(|token| token.is_word()).map(|token| token.text.to_owned()).collect()
        }
        _ => Vec::new(),
    }
}

fn statement(text: &str) -> Statement {
    let tokens = tokens(text);
    Statement {
        text: text.trim_end().to_owned(),
        names: declared(&tokens),
        words: tokens.iter().filter(|token| token.is_word()).map(|token| token.text.to_owned()).collect(),
        first: tokens.first().map_or_else(String::new, |token| token.text.to_owned()),
    }
}

/// The statements of the top level of `text`, without its directives.
fn statements(text: &str) -> Vec<Statement> {
    let tokens = tokens(text);
    let mut places = Vec::new();
    let mut depth = 0_usize;
    for (at, token) in tokens.iter().enumerate() {
        if depth == 0 && starts(text, at.checked_sub(1).map(|last| &tokens[last]), token) {
            places.push(token.start);
        }
        match token.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    places.push(text.len());
    let parts = places.windows(2).map(|ends| statement(&text[ends[0]..ends[1]]));
    parts.filter(|part| !part.first.is_empty() && !part.first.starts_with(['"', '\''])).collect()
}

impl File {
    /// The file `name` with the text `text`, after its scripts `scripts`.
    #[must_use]
    pub fn new(name: &str, scripts: &[String], text: &str) -> Self {
        let mut all: Vec<Statement> = scripts.iter().flat_map(|script| statements(script)).collect();
        let of_scripts = all.len();
        all.extend(statements(text));
        // The functions that define tests when they are called.
        let mut define: BTreeSet<&str> = TESTS.into_iter().collect();
        loop {
            let known = define.len();
            for part in &all {
                if part.words.iter().any(|word| define.contains(word.as_str())) {
                    define.extend(part.names.iter().map(String::as_str));
                }
            }
            if define.len() == known {
                break;
            }
        }
        let is_test =
            |part: &Statement| part.names.is_empty() && part.words.iter().any(|word| define.contains(word.as_str()));
        let tests = (of_scripts..all.len()).filter(|at| is_test(&all[*at])).collect();
        Self { name: name.to_owned(), tests, of_scripts, statements: all }
    }

    /// How many tests it has.
    #[must_use]
    pub fn count(&self) -> usize {
        self.tests.len()
    }

    /// The text of the file, without its scripts, with the test `test` and no other.
    #[must_use]
    pub fn own_part(&self, test: usize) -> String {
        let own = self.statements.iter().enumerate().skip(self.of_scripts);
        let own = own.filter(|(at, _)| *at == self.tests[test] || !self.tests.contains(at));
        own.map(|(_, part)| part.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// The text of the tests `kept` with the declarations that they use.
    #[must_use]
    pub fn part(&self, kept: &[usize]) -> String {
        let kept: Vec<usize> = kept.iter().map(|test| self.tests[*test]).collect();
        let mut used = BTreeSet::new();
        let mut left: Vec<usize> = kept.clone();
        while let Some(at) = left.pop() {
            if used.insert(at) {
                let words = &self.statements[at].words;
                let needs = |part: &Statement| {
                    part.names.iter().any(|name| words.contains(name))
                        || (part.names.is_empty() && self.is_about(part, at))
                };
                let needed = self.statements.iter().enumerate();
                left.extend(needed.filter(|(at, part)| !self.tests.contains(at) && needs(part)).map(|(at, _)| at));
            }
        }
        let texts: Vec<&str> = used.into_iter().map(|at| self.statements[at].text.as_str()).collect();
        texts.join("\n")
    }

    /// Whether `part`, which declares nothing, changes something that the statement at `at` declares.
    fn is_about(&self, part: &Statement, at: usize) -> bool {
        self.statements[at].names.contains(&part.first)
    }
}

/// Whether the name at `at` is a variable that a statement `let a, b;` declares without a value.
fn is_unset(tokens: &[Token<'_>], at: usize) -> bool {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let before = (0..at).rev().find(|before| !tokens[*before].is_word() && word(*before) != ",");
    let keyword = before.map_or(0, |before| before + 1);
    matches!(word(keyword), "let" | "var")
        && keyword < at
        && matches!(word(at - 1), "let" | "var" | ",")
        && matches!(word(at + 1), ";" | ",")
}

/// Whether the name at `at` is a variable that a statement declares with an empty array, which has no type for its elements.
fn is_empty_array(tokens: &[Token<'_>], at: usize) -> bool {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let is_declared = at > 0 && matches!(word(at - 1), "const" | "let" | "var");
    is_declared && word(at + 1) == "=" && word(at + 2) == "[" && word(at + 3) == "]"
}

/// Whether the name at `at` is a parameter of a method, `start(controller) {`.
fn is_of_method(tokens: &[Token<'_>], at: usize) -> bool {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let encloses = |open: &usize| word(*open) == "(" && closing(tokens, *open).is_some_and(|end| end > at);
    let Some(open) = (1..at).rev().find(encloses) else { return false };
    let is_alone = matches!(word(at - 1), "(" | ",") && matches!(word(at + 1), "," | ")");
    let has_name = tokens[open - 1].is_word() && !matches!(word(open - 1), "catch" | "for" | "if" | "switch" | "while");
    is_alone && has_name && closing(tokens, open).is_some_and(|end| word(end) == "{")
}

/// The class of errors at `at` is what a function of the harness waits for.
fn is_expected(tokens: &[Token<'_>], at: usize) -> bool {
    let before = |count: usize| at.checked_sub(count).map_or("", |at| tokens[at].text);
    let throws = before(1) == "(" && before(2) == "assert_throws_js";
    let rejects = before(1) == "," && before(3) == "(" && before(4) == "promise_rejects_js";
    (throws || rejects) && tokens.get(at + 1).is_some_and(|next| next.text == ",")
}

/// The address that a page of the suite gives to the text `text`, which the token at `at` gives to a `Request` or to
/// `Response.redirect`: a program has no page, so an address without a scheme is not one for it.
fn of_page(tokens: &[Token<'_>], at: usize) -> Option<String> {
    let before = |count: usize| at.checked_sub(count).map_or("", |at| tokens[at].text);
    let takes_address = before(1) == "(" && (before(2) == "Request" && before(3) == "new" || before(2) == "redirect");
    let text = tokens[at].text.strip_prefix(['"', '\''])?;
    let path = text.strip_suffix(['"', '\''])?;
    let path = path.strip_prefix("./").or_else(|| path.strip_prefix('/')).unwrap_or(path);
    (takes_address && !path.contains([':', '\\'])).then(|| format!("\"{PAGE}{path}\""))
}

/// The names that the module `harness` exports.
#[must_use]
pub fn exported(harness: &str) -> BTreeSet<String> {
    let lines = harness.lines().filter_map(|line| line.strip_prefix("export "));
    let names = lines.filter_map(|line| {
        let line = line.strip_prefix("async ").unwrap_or(line);
        let (_, rest) = line.split_once(' ')?;
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        Some(rest[..end].to_owned())
    });
    names.collect()
}

/// `text`, some statements of a file, as a module that imports from `harness` what it uses of `exported`. A name of `types` has
/// its type, and one that starts as an empty array has elements of that type.
#[must_use]
pub fn rewrite(text: &str, harness: &str, exported: &BTreeSet<String>, types: &Types) -> String {
    let tokens = tokens(text);
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let unset: BTreeSet<&str> = (0..tokens.len()).filter(|at| is_unset(&tokens, *at)).map(word).collect();
    let change = |at: usize| {
        let is_member = at > 0 && word(at - 1) == ".";
        match word(at) {
            "var" if !is_member => return Some("let".to_owned()),
            "==" => return Some("===".to_owned()),
            "!=" => return Some("!==".to_owned()),
            "self" if !is_member && word(at + 1) == "." => return Some(String::new()),
            "." if at > 0 && word(at - 1) == "self" && (at < 2 || word(at - 2) != ".") => return Some(String::new()),
            _ if of_page(&tokens, at).is_some() => return of_page(&tokens, at),
            "Array" | "Map" | "WeakMap" => return with_types(&tokens, at),
            class if ERROR_CLASSES.contains(&class) && is_expected(&tokens, at) => return Some(format!("\"{class}\"")),
            _ => {}
        }
        let (name, ty) = types.iter().find(|(typed, _)| !is_member && typed == word(at))?;
        if is_unset(&tokens, at) {
            return Some(format!("{name} = later<{ty}>()"));
        }
        if word(at + 1) == "=>" {
            return Some(format!("({name}: {ty})"));
        }
        if is_empty_array(&tokens, at) {
            return Some(format!("{name}: {ty}[]"));
        }
        let is_unset_too = unset.contains(name.as_str());
        if is_of_method(&tokens, at) {
            return (!is_unset_too).then(|| format!("{name}: {ty}"));
        }
        if is_declared(&tokens, at) {
            return Some(format!("{name}: {ty}"));
        }
        let is_read = is_unset_too && !matches!(word(at + 1), "=" | ":");
        is_read.then(|| format!("{name}!"))
    };
    let body = replaced(text, &tokens, change);
    let own: BTreeSet<String> = statements(&body).into_iter().flat_map(|part| part.names).collect();
    let words = self::tokens(&body);
    let mut used: BTreeSet<&str> = words.iter().map(|token| token.text).collect();
    used.insert("finished");
    let used: Vec<&str> = used.into_iter().filter(|word| exported.contains(*word) && !own.contains(*word)).collect();
    format!("import {{ {} }} from \"{harness}\";\n{body}\nawait finished();\n", used.join(", "))
}

/// The words of `text`.
pub(super) fn words(text: &str) -> BTreeSet<&str> {
    tokens(text).iter().filter(|token| token.is_word()).map(|token| token.text).collect()
}

/// Whether the brackets of `text` close.
#[must_use]
pub fn is_whole(text: &str) -> bool {
    let tokens = tokens(text);
    let mut at = 0;
    while at < tokens.len() {
        if matches!(tokens[at].text, "(" | "[" | "{") {
            let Some(end) = closing(&tokens, at) else { return false };
            at = end;
        } else {
            at += 1;
        }
    }
    true
}
