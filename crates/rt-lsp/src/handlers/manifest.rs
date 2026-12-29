//! `textDocument/completion` in `rt.toml`: the keys, the tables and the values that its schema has (040).
//!
//! A manifest being written does not parse yet, so the server reads its tokens, line by line.

use rt_json_core::Value;
use rt_project::schema::{DEFAULTS, Kind, SCHEMA, after, rules_of};
use rt_toml::Source;
use rt_toml::lexer::TokenKind;
use rtc_diag::source_map::LineIndex;

use crate::handlers::text_edit;
use crate::message::object;
use crate::overlay::offset;
use crate::server::Refusal;

/// The `CompletionItemKind` of the protocol.
const MODULE: i64 = 9;
const PROPERTY: i64 = 10;
const VALUE: i64 = 12;

/// A token that is not a space or a comment, and its bytes.
#[derive(Clone, Copy, Debug)]
struct Token {
    kind: TokenKind,
    start: usize,
    end: usize,
}

/// What a line has: a value may take several.
#[derive(Debug, Default)]
struct Line {
    start: usize,
    end: usize,
    tokens: Vec<Token>,
    /// Where its comment starts.
    comment: Option<usize>,
}

impl Line {
    fn is_header(&self) -> bool {
        self.tokens.first().is_some_and(|token| token.kind == TokenKind::LeftSquareBracket)
    }

    /// The `[` or `[[` of a header.
    fn brackets(&self) -> usize {
        self.tokens.iter().take(2).take_while(|token| token.kind == TokenKind::LeftSquareBracket).count()
    }

    /// The tokens of its key, or of the name of its table.
    fn key(&self) -> &[Token] {
        let from = if self.is_header() { self.brackets() } else { 0 };
        let ends = |token: &Token| matches!(token.kind, TokenKind::Equals | TokenKind::RightSquareBracket);
        let to = self.tokens.iter().position(ends).unwrap_or(self.tokens.len());
        &self.tokens[from..to]
    }
}

/// The lines of a manifest.
fn lines(text: &str) -> Vec<Line> {
    let mut lines = vec![Line::default()];
    let mut depth = 0_usize;
    for token in Source::new(text).lex() {
        let (kind, start, end) = (token.kind(), token.span().start(), token.span().end());
        let Some(line) = lines.last_mut() else { break };
        line.end = start;
        match kind {
            TokenKind::Newline if depth == 0 || line.is_header() => {
                depth = 0;
                lines.push(Line { start: end, end, ..Line::default() });
                continue;
            }
            TokenKind::Comment => line.comment = Some(start),
            TokenKind::Whitespace | TokenKind::Newline | TokenKind::Eof => {}
            _ => line.tokens.push(Token { kind, start, end }),
        }
        match kind {
            TokenKind::LeftSquareBracket | TokenKind::LeftCurlyBracket => depth += 1,
            TokenKind::RightSquareBracket | TokenKind::RightCurlyBracket => depth = depth.saturating_sub(1),
            _ => {}
        }
        line.end = end;
    }
    lines
}

/// The names of a dotted key.
fn path_of<'t>(text: &'t str, key: &[Token]) -> Vec<&'t str> {
    let names = key.iter().filter(|token| token.kind != TokenKind::Dot);
    names.map(|token| text[token.start..token.end].trim_matches(['"', '\''])).collect()
}

/// Something that fits.
struct Item {
    name: String,
    kind: i64,
    detail: Option<String>,
}

/// What a manifest declares, and the line that a cursor is on.
struct Manifest<'t> {
    text: &'t str,
    /// The tables and the keys of the other lines, by their whole path.
    declared: Vec<Vec<&'t str>>,
    /// The table that the line is in.
    table: Vec<&'t str>,
    line: Line,
}

impl<'t> Manifest<'t> {
    fn of(text: &'t str, at: usize) -> Option<Self> {
        let mut declared = Vec::new();
        let (mut table, mut own) = (Vec::new(), None);
        for line in lines(text) {
            let is_own = line.start <= at && at <= line.end;
            let key = path_of(text, line.key());
            if is_own {
                own = Some((table.clone(), line));
                continue;
            }
            if line.is_header() {
                table.clone_from(&key);
                declared.push(key);
            } else if !key.is_empty() {
                declared.push([table.as_slice(), &key].concat());
            }
        }
        let (table, line) = own?;
        Some(Self { text, declared, table, line })
    }

    /// The keys that the table of the line lacks. One inside a table that is written apart belongs there.
    fn keys(&self) -> Vec<Item> {
        let apart = self.declared.iter().filter(|path| !self.table.starts_with(path));
        let apart: Vec<&Vec<&str>> = apart.collect();
        let missing = SCHEMA.iter().filter_map(|(rule, kind)| {
            let rest = after(rule, &self.table).filter(|rest| !rest.is_empty() && !rest.contains('*'))?;
            let full: Vec<&str> = self.table.iter().copied().chain(rest.split('.')).collect();
            if apart.iter().any(|path| full.starts_with(path)) {
                return None;
            }
            let default = DEFAULTS.iter().find(|(key, _)| key.split('.').eq(full.iter().copied()));
            let default = default.map(|(_, value)| format!("; {value} by default")).unwrap_or_default();
            Some(Item { name: rest.to_owned(), kind: PROPERTY, detail: Some(kind.name() + &default) })
        });
        missing.collect()
    }

    /// The tables that the manifest lacks: those of `[[name]]` are lists.
    fn tables(&self) -> Vec<Item> {
        let is_list = self.line.brackets() > 1;
        let lists = SCHEMA.iter().filter(|(_, kind)| matches!(kind, Kind::Rules(_))).map(|(rule, _)| *rule);
        let before = |rule: &'static str| rule.match_indices('.').map(move |(dot, _)| &rule[..dot]);
        let tables = SCHEMA.iter().flat_map(|(rule, _)| before(rule)).filter(|name| !name.contains('*'));
        let mut found: Vec<&str> = if is_list { lists.collect() } else { tables.collect() };
        found.sort_unstable();
        found.dedup();
        let is_missing =
            |name: &&str| is_list || !self.declared.iter().any(|path| name.split('.').eq(path.iter().copied()));
        found
            .into_iter()
            .filter(is_missing)
            .map(|name| Item { name: name.to_owned(), kind: MODULE, detail: None })
            .collect()
    }

    /// The values of the key of the line, when the schema has them all.
    fn values(&self) -> Vec<Item> {
        let path = [self.table.as_slice(), &path_of(self.text, self.line.key())].concat();
        let kind = rules_of(&path).into_iter().find(|(rest, _)| rest.is_empty()).map(|(_, kind)| kind);
        let values = match kind {
            Some(Kind::Word(words)) => words.iter().map(|word| format!("\"{word}\"")).collect(),
            Some(Kind::Switch) => vec!["false".to_owned(), "true".to_owned()],
            Some(Kind::WordOrOff(words)) => {
                words.iter().map(|word| format!("\"{word}\"")).chain(["false".to_owned()]).collect()
            }
            Some(Kind::PathOrOff | Kind::PolicyOrOff | Kind::DurationOrOff) => vec!["false".to_owned()],
            _ => Vec::new(),
        };
        values.into_iter().map(|name| Item { name, kind: VALUE, detail: None }).collect()
    }

    /// What fits at a byte of the line, and the bytes that it replaces.
    fn fits(&self, at: usize) -> Option<((usize, usize), Vec<Item>)> {
        if self.line.comment.is_some_and(|start| start < at) {
            return None;
        }
        let around = |tokens: &[Token]| {
            match tokens {
                [] => Some((at, at)),
                [first, .., last] => Some((first.start, last.end)),
                [one] => Some((one.start, one.end)),
            }
            .filter(|(start, end)| *start <= at && at <= *end)
        };
        let equals = self.line.tokens.iter().position(|token| token.kind == TokenKind::Equals);
        if self.line.is_header() {
            let opened = self.line.tokens[self.line.brackets() - 1].end;
            let closed = self.line.tokens.iter().find(|token| token.kind == TokenKind::RightSquareBracket);
            let is_inside = opened <= at && closed.is_none_or(|token| at <= token.start);
            return Some((around(self.line.key()).filter(|_| is_inside)?, self.tables()));
        }
        match equals.map(|equals| (self.line.tokens[equals], &self.line.tokens[equals + 1..])) {
            Some((equals, value)) if equals.end <= at => {
                let is_whole = |token: &Token| {
                    matches!(token.kind, TokenKind::Atom | TokenKind::BasicString | TokenKind::LiteralString)
                };
                let fits = value.len() < 2 && value.iter().all(is_whole);
                Some((around(value).filter(|_| fits)?, self.values()))
            }
            _ => Some((around(self.line.key())?, self.keys())),
        }
    }
}

/// `textDocument/completion` in a manifest.
///
/// # Errors
///
/// When the parameters have no position.
pub fn answer(text: &str, params: &Value) -> Result<Value, Refusal> {
    let index = LineIndex::new(text);
    let at = params.get("position").and_then(|position| offset(&index, position)).ok_or_else(Refusal::parameters)?;
    let at = at as usize;
    let found = Manifest::of(index.text(), at).and_then(|manifest| manifest.fits(at));
    let Some(((start, end), mut items)) = found else { return Ok(Value::Array(Vec::new())) };
    let byte = |byte: usize| u32::try_from(byte).unwrap_or(u32::MAX);
    items.sort_by(|a, b| a.name.cmp(&b.name));
    let written = items.into_iter().map(|item| {
        let edit = text_edit(&index, (byte(start), byte(end)), &item.name);
        let detail = item.detail.map(|detail| ("detail", detail.into()));
        object([("label", item.name.into()), ("kind", item.kind.into()), ("textEdit", edit)].into_iter().chain(detail))
    });
    Ok(Value::Array(written.collect()))
}
