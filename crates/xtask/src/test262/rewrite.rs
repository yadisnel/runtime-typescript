//! The rewrite of a test262 test, a script of JavaScript, as a module of rt: `var` is `let`, `==` is `===`, the
//! functions of the harness are the ones with types of `harness.ts`, a test over every class of typed array is one block
//! for each class, and the names the caller gives a type to are declared with it. The rewrite looks at tokens and
//! changes nothing else; a test that needs more is left out by the checkers.

use std::collections::BTreeSet;

/// The classes of typed arrays of numbers, those of `testTypedArray.js`.
const NUMBER_ARRAYS: [&str; 10] = [
    "Float64Array",
    "Float32Array",
    "Float16Array",
    "Int32Array",
    "Int16Array",
    "Int8Array",
    "Uint32Array",
    "Uint16Array",
    "Uint8Array",
    "Uint8ClampedArray",
];
/// The classes of typed arrays of `bigint`.
const BIGINT_ARRAYS: [&str; 2] = ["BigInt64Array", "BigUint64Array"];
/// Those of numbers with decimals.
const FLOAT_ARRAYS: [&str; 3] = ["Float64Array", "Float32Array", "Float16Array"];
/// The classes of the errors that a test waits for.
pub(crate) const ERROR_CLASSES: [&str; 10] = [
    "AggregateError",
    "Error",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SuppressedError",
    "SyntaxError",
    "Test262Error",
    "TypeError",
    "URIError",
];
/// The words before which a `/` starts a regular expression.
const BEFORE_REGEX: [&str; 10] = ["return", "typeof", "case", "in", "of", "void", "delete", "throw", "new", "else"];

/// A token outside comments and spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    pub(crate) text: &'a str,
    pub(crate) start: usize,
}

impl Token<'_> {
    pub(crate) fn end(&self) -> usize {
        self.start + self.text.len()
    }

    pub(crate) fn is_word(&self) -> bool {
        self.text.starts_with(is_word_part)
    }
}

fn is_word_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '\\'
}

/// The length of the literal that starts `text` and ends in `end`, without looking inside `[…]` if it is a regular
/// expression.
fn quoted(text: &str, end: char) -> usize {
    let (mut escaped, mut class) = (false, false);
    for (at, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' if end == '/' => class = true,
            ']' if class => class = false,
            c if c == end && !class => return at + c.len_utf8(),
            _ => {}
        }
    }
    text.len()
}

/// The length of the token that starts `text`, after `last`.
fn token_length(text: &str, last: Option<&Token<'_>>) -> usize {
    let first = text.chars().next().unwrap_or_default();
    let after_value = last.is_some_and(|last| match last.text {
        ")" | "]" | "}" => true,
        word => {
            (last.is_word() && !BEFORE_REGEX.contains(&word))
                || word.starts_with(['"', '\'', '`'])
                || (word.starts_with('/') && word.len() > 1)
        }
    });
    match first {
        '"' | '\'' | '`' => quoted(text, first),
        '/' if !after_value => {
            let body = quoted(text, '/');
            body + text[body..].find(|c| !is_word_part(c)).unwrap_or(text.len() - body)
        }
        c if is_word_part(c) => text.find(|c| !is_word_part(c)).unwrap_or(text.len()),
        _ => {
            let operator = ["===", "!==", "==", "!=", "=>"].iter().find(|operator| text.starts_with(**operator));
            operator.map_or(first.len_utf8(), |operator| operator.len())
        }
    }
}

pub(crate) fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut out: Vec<Token<'_>> = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        at += if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if first.is_whitespace() {
            first.len_utf8()
        } else {
            let length = token_length(rest, out.last());
            out.push(Token { text: &rest[..length], start: at });
            length
        };
    }
    out
}

/// `text` with the change that `change` gives for each token, by its place.
pub(crate) fn replaced<'a>(text: &'a str, tokens: &[Token<'a>], change: impl Fn(usize) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut done = 0;
    for (at, token) in tokens.iter().enumerate() {
        if let Some(new) = change(at) {
            out.push_str(&text[done..token.start]);
            out.push_str(&new);
            done = token.end();
        }
    }
    out.push_str(&text[done..]);
    out
}

/// A call of the harness that runs a function for each class of typed array.
struct ForEachClass<'a> {
    /// The tokens of the call, without the `;`.
    call: std::ops::Range<usize>,
    /// The tokens of the body, without its braces.
    body: std::ops::Range<usize>,
    classes: &'static [&'static str],
    class: &'a str,
    /// The function that makes the argument of a constructor from an array.
    make: Option<&'a str>,
}

/// The place after the bracket that closes the one at `open`.
pub(crate) fn closing(tokens: &[Token<'_>], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if depth == 0 {
            return Some(at + 1);
        }
    }
    None
}

fn for_each_class<'a>(tokens: &[Token<'a>], at: usize) -> Option<ForEachClass<'a>> {
    let classes: &[&str] = match tokens[at].text {
        "testWithTypedArrayConstructors" => &NUMBER_ARRAYS,
        "testWithBigIntTypedArrayConstructors" => &BIGINT_ARRAYS,
        _ => return None,
    };
    let text = |at: usize| tokens.get(at).map_or("", |token| token.text);
    if text(at + 1) != "(" {
        return None;
    }
    let end = closing(tokens, at + 1)?;
    let mut next = at + 2;
    next += usize::from(text(next) == "function");
    // The parameters: `(TA, makeCtorArg)`, or `TA` before an arrow.
    let (names, after) = if text(next + 1) == "=>" {
        (vec![text(next)], next + 1)
    } else {
        let after = closing(tokens, next).filter(|_| text(next) == "(")?;
        ((next + 1..after - 1).map(text).filter(|text| *text != ",").collect(), after)
    };
    let body = after + usize::from(text(after) == "=>");
    let close = closing(tokens, body).filter(|_| text(body) == "{")?;
    let (class, make) = match names[..] {
        [class] => (class, None),
        [class, make] => (class, Some(make)),
        _ => return None,
    };
    // The other arguments: the classes, the kinds of arguments and the kinds that do not do. The block tests one kind,
    // the argument as it is.
    let rest: Vec<&str> = (close..end - 1).map(text).collect();
    let classes = match rest.get(1) {
        None | Some(&("null" | "undefined")) => classes,
        Some(&"floatArrayConstructors") => &FLOAT_ARRAYS,
        Some(_) => return None,
    };
    let as_it_is = "\"passthrough\"";
    let kinds = match rest.get(3) {
        Some(&"[") => {
            rest.iter().skip_while(|text| **text != "[").take_while(|text| **text != "]").any(|t| *t == as_it_is)
        }
        _ => !rest.contains(&as_it_is),
    };
    kinds.then_some(ForEachClass { call: at..end, body: body + 1..close - 1, classes, class, make })
}

/// `text` with each call over the classes of typed arrays as a block for each class.
fn with_classes(text: &str) -> String {
    let tokens = tokens(text);
    let mut out = String::new();
    let (mut done, mut at) = (0, 0);
    while at < tokens.len() {
        let Some(each) = for_each_class(&tokens, at) else {
            at += 1;
            continue;
        };
        out.push_str(&text[done..tokens[at].start]);
        let body = &tokens[each.body.clone()];
        let inside = body.first().map_or("", |first| &text[first.start..tokens[each.body.end].start]);
        let words = self::tokens(inside);
        for class in each.classes {
            let named = |at: usize| match words[at].text {
                _ if at > 0 && words[at - 1].text == "." => None,
                word if word == each.class => Some((*class).to_owned()),
                word if Some(word) == each.make => Some("arrayArgument".to_owned()),
                _ => None,
            };
            out.push_str("{\n");
            out.push_str(&replaced(inside, &words, named));
            out.push_str("}\n");
        }
        done = tokens[each.call.end - 1].end();
        at = each.call.end;
    }
    out.push_str(&text[done..]);
    out
}

/// Whether the word at `at` is declared there with neither a type nor a value: a parameter, or a variable of `let`.
pub(crate) fn is_declared(tokens: &[Token<'_>], at: usize) -> bool {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let Some(before) = at.checked_sub(1).map(word) else { return false };
    if matches!(before, "let" | "var") {
        return matches!(word(at + 1), ";" | ",");
    }
    if !matches!(before, "(" | ",") || !matches!(word(at + 1), "," | ")") {
        return false;
    }
    let Some(open) =
        (0..at).rev().find(|open| word(*open) == "(" && closing(tokens, *open).is_some_and(|end| end > at))
    else {
        return false;
    };
    let of_function = (open.saturating_sub(3)..open).any(|at| word(at) == "function")
        && (open.saturating_sub(3)..open)
            .all(|at| !matches!(word(at), "(" | ")" | "{" | "}" | ";") || word(at + 1) == "function");
    of_function || closing(tokens, open).is_some_and(|end| word(end) == "=>")
}

/// The types of what a collection holds when nothing in `new Map()` says it: the official compiler gives `any` to these,
/// which rt does not take. It gives `unknown` to a `Set`, so a `Set` is not one of them.
const UNTYPED: [(&str, &str); 3] = [("Array", "unknown"), ("Map", "unknown, unknown"), ("WeakMap", "WeakKey, unknown")];

/// The class at `at` with the types of what it holds, when it makes an empty collection or an array of a length.
pub(crate) fn with_types(tokens: &[Token<'_>], at: usize) -> Option<String> {
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let (class, types) = UNTYPED.iter().find(|(class, _)| *class == word(at))?;
    let is_made = at > 0 && word(at - 1) == "new";
    let is_empty = word(at + 1) == "(" && word(at + 2) == ")";
    let has_length = *class == "Array" && word(at + 3) == ")" && word(at + 2).parse::<u32>().is_ok();
    (is_made && (is_empty || has_length)).then(|| format!("{class}<{types}>"))
}

/// Whether the array made at `at` is the value of a variable without a type: `const held = new Array()`. The official
/// compiler lets the test read numbers from it.
fn is_held(tokens: &[Token<'_>], at: usize) -> bool {
    let before = |count: usize| at.checked_sub(count).map_or("", |at| tokens[at].text);
    tokens[at].text == "Array" && before(2) == "=" && matches!(before(4), "var" | "let" | "const")
}

/// The names of the harness that a test may use.
const NAMES: [&str; 30] = [
    "$DETACHBUFFER",
    "$DONE",
    "$DONOTEVALUATE",
    "NaNs",
    "Test262Error",
    "arrayArgument",
    "assert",
    "assertRelativeDateMs",
    "asyncTest",
    "buildString",
    "byteConversionValues",
    "checkSequence",
    "checkSettledPromises",
    "compareArray",
    "date_1899_end",
    "date_1900_start",
    "date_1969_end",
    "date_1970_start",
    "date_1999_end",
    "date_2000_start",
    "date_2099_end",
    "date_2100_start",
    "decimalToHexString",
    "decimalToPercentHexString",
    "end_of_time",
    "matchValidator",
    "start_of_time",
    "testExtendedCharacterClass",
    "testPropertyEscapes",
    "testPropertyOfStrings",
];

/// The module of rt for the test `text`, without its front matter; `harness` is the path of `harness.ts` in an import
/// and `types` the type of each name that the test declares and rt cannot infer.
#[must_use]
pub fn rewrite(text: &str, harness: &str, types: &[(String, String)]) -> String {
    let text = with_classes(text);
    let tokens = tokens(&text);
    let word = |at: usize| tokens.get(at).map_or("", |token| token.text);
    let change = |at: usize| {
        if let Some(class) = with_types(&tokens, at).filter(|_| !is_held(&tokens, at)) {
            return Some(class);
        }
        let member = at > 0 && word(at - 1) == ".";
        let thrown = at >= 4 && word(at - 1) == "(" && word(at - 2).starts_with("throws") && word(at - 4) == "assert";
        match word(at) {
            "var" if !member => Some("let".to_owned()),
            "==" => Some("===".to_owned()),
            "!=" => Some("!==".to_owned()),
            "assert" if !member && word(at + 1) == "(" => Some("assert.ok".to_owned()),
            "asyncTest" if !member => Some("await asyncTest".to_owned()),
            // The class goes by its name: a class is no value in rt.
            class if thrown && word(at + 1) == "," && ERROR_CLASSES.contains(&class) => Some(format!("\"{class}\"")),
            name if !member => {
                let (_, ty) = types.iter().find(|(typed, _)| typed == name)?;
                if word(at + 1) == "=>" {
                    return Some(format!("({name}: {ty})"));
                }
                let is_variable = at > 0 && matches!(word(at - 1), "let" | "var");
                let undefined = if is_variable { " | undefined" } else { "" };
                is_declared(&tokens, at).then(|| format!("{name}: {ty}{undefined}"))
            }
            _ => None,
        }
    };
    let body = replaced(&text, &tokens, change);
    let words: BTreeSet<&str> = self::tokens(&body).iter().map(|token| token.text).collect();
    let mut used: Vec<&str> = NAMES.into_iter().filter(|name| words.contains(name)).collect();
    // A test that ends later says so with `$DONE`.
    let end = if words.contains("$DONE") { "await finished;" } else { "export {};" };
    used.extend(words.contains("$DONE").then_some("finished"));
    let import =
        if used.is_empty() { String::new() } else { format!("import {{ {} }} from \"{harness}\";\n", used.join(", ")) };
    format!("{import}{}\n{end}\n", body.trim_end())
}

/// The first member that `text` uses of an object of `members` and that `members` does not have, as `Object.create`.
#[must_use]
pub fn unlisted(text: &str, members: &BTreeSet<String>) -> Option<String> {
    let tokens = tokens(text);
    tokens.windows(3).enumerate().find_map(|(at, three)| {
        let [object, dot, name] = three else { return None };
        let is_member = at > 0 && tokens[at - 1].text == ".";
        if is_member || dot.text != "." || name.text == "prototype" || !name.is_word() {
            return None;
        }
        let member = format!("{}.{}", object.text, name.text);
        let of_object = format!("{}.", object.text);
        let listed = members.range(of_object.clone()..).next().is_some_and(|next| next.starts_with(&of_object));
        (listed && !members.contains(&member)).then_some(member)
    })
}
