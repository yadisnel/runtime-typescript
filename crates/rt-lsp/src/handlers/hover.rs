//! `textDocument/hover`: what a name is, its type and its documentation.

use rt_json_core::Value;
use rt_project::analysis::Analysis;
use rtc_diag::source_map::LineIndex;
use rtc_syntax::docs::documentation;

use crate::handlers::UriOf;
use crate::handlers::navigation::{mentions, position};
use crate::language::Asked;
use crate::message::object;
use crate::names::{Access, Place, Units};
use crate::outline::{Declaration, What, declarations};
use crate::overlay::range;
use crate::server::Refusal;
use crate::types::{declared_type, type_at};

/// The type of a function as its declaration writes it: `(n: number): string` for `(n: number) => string`.
#[must_use]
pub fn signature(shown: &str) -> Option<String> {
    let open = shown.find('(')?;
    let mut depth = 0_usize;
    for (at, c) in shown[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let (params, rest) = shown.split_at(open + at + 1);
            return Some(format!("{params}: {}", rest.strip_prefix(" => ")?));
        }
    }
    None
}

/// A declaration in one line, with its type when it is known: `const tile: Shape`.
#[must_use]
pub fn line(declaration: &Declaration, ty: Option<&str>) -> String {
    let Declaration { what, name, .. } = declaration;
    let word = what.word();
    let named = format!("{word} {name}");
    match (what, ty) {
        (What::Class | What::Interface | What::Alias | What::Enum | What::EnumMember | What::Constructor, _)
        | (_, None) => named,
        (What::Function | What::Method, Some(ty)) => {
            signature(ty).map_or_else(|| format!("{named}: {ty}"), |signature| format!("{named}{signature}"))
        }
        (_, Some(ty)) => format!("{named}: {ty}"),
    }
}

/// The type of what a request asks about: at a use, that of the value there; else, that of the declaration.
fn shown_type(analysis: &Analysis, units: &Units<'_>, uses: Option<(usize, u32)>, declared: Place) -> Option<String> {
    let at_use = uses.and_then(|(source, offset)| type_at(analysis, units.0.get(&source)?, offset));
    let ty = at_use.or_else(|| declared_type(analysis, units.0.get(&declared.source)?, declared.start))?;
    Some(analysis.checked.program.types.display(ty))
}

/// `textDocument/hover`.
///
/// # Errors
///
/// When the parameters have no position.
pub fn answer(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let offset = position(asked, params)?;
    let found = mentions(asked, params)?;
    let project = asked.project;
    let (Some(analysis), Some(names), Some(mention)) = (&project.analysis, project.names(), found.first()) else {
        return Ok(Value::Null);
    };
    let units = Units::of(analysis);
    let declared = names.behind(mention.declared);
    let Some(unit) = units.0.get(&declared.source) else { return Ok(Value::Null) };
    let all = declarations(declared.source, unit.ast);
    let Some(declaration) = all.iter().find(|declaration| declaration.place == declared) else {
        return Ok(Value::Null);
    };
    let uses = (mention.access == Access::Use).then_some((asked.source, offset));
    let ty = shown_type(analysis, &units, uses, declared);
    let mut text = format!("```ts\n{}\n```", line(declaration, ty.as_deref()));
    if let Some(said) = documentation(&project.sources[declared.source].text, declaration.whole.start) {
        text = format!("{text}\n\n{said}");
    }
    if let Some(note) = project.notes().and_then(|notes| notes.of_variable(declaration)) {
        text = format!("{text}\n\n{note}");
    }
    let contents = object([("kind", "markdown".into()), ("value", text.into())]);
    let index = LineIndex::new(&project.sources[asked.source].text);
    let place = mention.place;
    Ok(object([("contents", contents), ("range", range(&index, (place.start, place.end)))]))
}

#[cfg(test)]
mod tests {
    use super::signature;

    #[test]
    fn a_type_of_a_function_is_written_as_its_declaration() {
        let cases = [
            ("(n: number) => string", Some("(n: number): string")),
            ("<T>(f: (n: number) => T) => T[]", Some("<T>(f: (n: number) => T): T[]")),
            ("() => (n: number) => void", Some("(): (n: number) => void")),
            ("number", None),
            ("{ (n: number): string; (s: string): number; }", None),
        ];
        for (shown, want) in cases {
            assert_eq!(signature(shown).as_deref(), want, "{shown}");
        }
    }
}
