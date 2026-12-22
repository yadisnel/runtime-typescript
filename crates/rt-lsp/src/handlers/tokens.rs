//! `textDocument/semanticTokens/full`: what each name is, for its colour.

use std::collections::HashMap;

use rt_json_core::Value;
use rtc_diag::Origin;
use rtc_diag::source_map::LineIndex;

use crate::handlers::UriOf;
use crate::language::Asked;
use crate::message::object;
use crate::names::{Access, Place, Units};
use crate::outline::{What, declarations};
use crate::server::Refusal;

/// The kinds of token, by the number that a token has.
pub const TYPES: [&str; 11] = [
    "function",
    "class",
    "interface",
    "type",
    "enum",
    "enumMember",
    "variable",
    "parameter",
    "property",
    "method",
    "namespace",
];

/// What else a token is, by its bit.
pub const MODIFIERS: [&str; 3] = ["declaration", "readonly", "defaultLibrary"];

const DECLARATION: i64 = 1;
const READONLY: i64 = 1 << 1;
const DEFAULT_LIBRARY: i64 = 1 << 2;

/// The number of the kind of a declaration, and its modifiers.
fn kind(what: What) -> (i64, i64) {
    let (name, modifiers) = match what {
        What::Function => ("function", 0),
        What::Class => ("class", 0),
        What::Interface => ("interface", 0),
        What::Alias => ("type", 0),
        What::Enum => ("enum", 0),
        What::EnumMember => ("enumMember", READONLY),
        What::Const => ("variable", READONLY),
        What::Let | What::Var => ("variable", 0),
        What::Parameter => ("parameter", 0),
        What::Property => ("property", 0),
        What::Method | What::Constructor => ("method", 0),
    };
    (number(name), modifiers)
}

fn number(name: &str) -> i64 {
    TYPES.iter().position(|known| *known == name).and_then(|at| i64::try_from(at).ok()).unwrap_or(0)
}

/// A line, a character, a length in UTF-16 units, a kind and its modifiers.
type Token = [i64; 5];

/// The tokens as the protocol writes them: each one from the start of the one before.
fn relative(tokens: &[Token]) -> Vec<Value> {
    let mut before = (0, 0);
    let mut out = Vec::with_capacity(tokens.len() * 5);
    for [line, character, length, kind, modifiers] in tokens {
        let lines = line - before.0;
        let characters = if lines == 0 { character - before.1 } else { *character };
        out.extend([lines, characters, *length, *kind, *modifiers].map(Value::from));
        before = (*line, *character);
    }
    out
}

/// `textDocument/semanticTokens/full`.
///
/// # Errors
///
/// None; the type is that of the handlers.
pub fn answer(asked: Asked<'_>, _: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let project = asked.project;
    let (Some(analysis), Some(names)) = (&project.analysis, project.names()) else { return Ok(Value::Null) };
    let units = Units::of(analysis);
    // Only the modules that declare a name of this one.
    let mut known: HashMap<usize, HashMap<Place, What>> = HashMap::new();
    let mut of = |place: Place| {
        let declared = known.entry(place.source).or_insert_with(|| {
            let module = units.0.get(&place.source).map(|unit| declarations(place.source, unit.ast));
            module.unwrap_or_default().into_iter().map(|one| (one.place, one.what)).collect()
        });
        declared.get(&place).copied()
    };
    let text = &project.sources[asked.source].text;
    let index = LineIndex::new(text);
    let mut tokens: Vec<Token> = Vec::new();
    for mention in names.of_source(asked.source) {
        let declared = names.behind(mention.declared);
        let whole_module = declared.start == declared.end;
        let (kind, mut modifiers) = match of(declared) {
            Some(what) => kind(what),
            // The path of a module is a string; the name given to one is not.
            None if whole_module && mention.declared != declared => (number("namespace"), 0),
            None => continue,
        };
        if mention.access == Access::Declaration {
            modifiers |= DECLARATION;
        }
        if matches!(project.sources[declared.source].origin, Origin::Standard(_)) {
            modifiers |= DEFAULT_LIBRARY;
        }
        let Place { start, end, .. } = mention.place;
        let at = index.position(start);
        let length = text[start as usize..end as usize].encode_utf16().count();
        let length = i64::try_from(length).unwrap_or(0);
        tokens.push([i64::from(at.line) - 1, i64::from(at.column) - 1, length, kind, modifiers]);
    }
    tokens.sort_unstable();
    // The two names of `{ name }` are one token.
    tokens.dedup_by_key(|[line, character, ..]| (*line, *character));
    Ok(object([("data", Value::Array(relative(&tokens)))]))
}
