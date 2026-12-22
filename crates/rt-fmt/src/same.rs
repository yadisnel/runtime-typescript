//! Whether two trees are the same program. The trees are compared by their debug text without what formatting may
//! change: where each node is, how a string is written, empty statements, and the spaces JSX drops.

use std::fmt::Debug;

use rtc_swc::ast::ModuleItem;

/// Whether the items of a formatted file are those of the file it comes from in the order `order`.
pub fn same(before: &[ModuleItem], order: &[usize], after: &[ModuleItem]) -> bool {
    order.len() == after.len() && order.iter().zip(after).all(|(&at, after)| tokens(&before[at]) == tokens(after))
}

/// The words, strings and signs of the debug text of a node.
fn tokens(node: &impl Debug) -> Vec<String> {
    let text = format!("{node:?}");
    let mut tokens = Tokens { rest: &text, kept: Vec::new() };
    while let Some(token) = tokens.next() {
        match token {
            "span" | "dot3_token" | "this_span" | "spread" => tokens.skip_span(),
            "Str" if tokens.rest.starts_with(" {") => tokens.string(),
            "cooked" => tokens.skip_cooked(),
            "JSXText" => tokens.element_text(),
            "Empty" => {
                tokens.skip_past(")");
            }
            "," | ":" => {}
            other => tokens.kept.push(other.to_owned()),
        }
    }
    tokens.kept
}

struct Tokens<'t> {
    rest: &'t str,
    kept: Vec<String>,
}

impl<'t> Tokens<'t> {
    fn next(&mut self) -> Option<&'t str> {
        let text = self.rest.trim_start();
        let first = text.chars().next()?;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let length = match first {
            '"' => quoted(text),
            c if is_word(c) => text.find(|c| !is_word(c)).unwrap_or(text.len()),
            c => c.len_utf8(),
        };
        let (token, after) = text.split_at(length);
        self.rest = after;
        Some(token)
    }

    /// Skips `text` and what is before it, and gives what was before it.
    fn skip_past(&mut self, text: &str) -> &'t str {
        let (before, after) = self.rest.split_once(text).unwrap_or((self.rest, ""));
        self.rest = after;
        before
    }

    /// Skips a span, and keeps whether there is one when that is optional.
    fn skip_span(&mut self) {
        let value = self.rest.trim_start_matches([':', ' ']);
        if value.starts_with("None") {
            return;
        }
        if value.starts_with("Some(") {
            self.kept.push("Some".to_owned());
        }
        self.rest = value.trim_start_matches("Some(").trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    }

    /// Keeps the value of a string, whose debug text escapes nothing, and skips the way it is written.
    fn string(&mut self) {
        self.skip_past("value: \"");
        let value = self.skip_past("\", raw: ");
        self.kept.push(format!("\"{value}\""));
        if self.next() == Some("Some") {
            self.next();
            self.next();
        }
    }

    /// Skips the value of a part of a template: the way it is written gives it.
    fn skip_cooked(&mut self) {
        if self.rest.starts_with(": Some(") {
            self.skip_past("\"), raw");
        }
    }

    /// Keeps the text of an element as JSX reads it, unless nothing is left.
    fn element_text(&mut self) {
        self.skip_past("\", raw: ");
        let raw = self.next().unwrap_or_default().trim_matches('"').replace("\\t", " ").replace("\\r", " ");
        self.skip_past(")");
        let lines: Vec<&str> = raw.split("\\n").collect();
        let last = lines.len() - 1;
        let kept = lines.iter().enumerate().map(|(at, line)| {
            let line = if at > 0 { line.trim_start_matches(' ') } else { line };
            if at < last { line.trim_end_matches(' ') } else { line }
        });
        let kept: Vec<&str> = kept.filter(|line| !line.is_empty()).collect();
        if !kept.is_empty() {
            self.kept.push(format!("\"{}\"", kept.join(" ")));
        }
    }
}

/// The length of the string a text starts with.
fn quoted(text: &str) -> usize {
    let mut escaped = false;
    let end = text.char_indices().skip(1).find(|(_, c)| {
        let ends = *c == '"' && !escaped;
        escaped = *c == '\\' && !escaped;
        ends
    });
    end.map_or(text.len(), |(at, _)| at + 1)
}
