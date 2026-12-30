//! The JSON Schema 2020-12 of a type (048 FR-006), as the text that `jsonSchema` reads when the program runs, and the
//! words that the issues of a validator have for a type.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rtc_analysis::validated::{Asked, Kind, Refinements};
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId};

use crate::context::{Lower, ModuleCx};

/// The word for the kind of value that a type with parts, or without a single value, asks.
pub(crate) fn shown(kind: &Kind) -> &'static str {
    match kind {
        Kind::Unknown => "unknown",
        Kind::Null => "null",
        Kind::Undefined => "undefined",
        Kind::Boolean | Kind::BooleanLiteral(_) => "boolean",
        Kind::Number | Kind::NumberLiteral(_) => "number",
        Kind::Native(native) => native.name(),
        Kind::Decimal => "decimal",
        Kind::Text | Kind::TextLiteral(_) => "string",
        Kind::List(_) | Kind::Tuple(_) => "array",
        Kind::Object(_) | Kind::Instance(_) => "object",
        Kind::Union(_) => "union",
    }
}

/// The value of a literal type as JSON writes it.
pub(crate) fn literal_text(kind: &Kind) -> String {
    match kind {
        Kind::TextLiteral(text) => quoted(text),
        Kind::NumberLiteral(bits) => rt_jsnum::number::to_string(f64::from_bits(*bits)),
        Kind::BooleanLiteral(value) => value.to_string(),
        other => shown(other).to_owned(),
    }
}

/// The end of a JSON pointer for the property `name` (RFC 6901).
pub(crate) fn pointer(name: &str) -> String {
    format!("/{}", name.replace('~', "~0").replace('/', "~1"))
}

/// `text` as a string of JSON.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                // Writing in a string does not fail.
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A schema under construction.
#[derive(Default)]
struct Schema {
    /// The types that are inside themselves, which need a name.
    named: Vec<TypeId>,
    /// The text of each named type that is ready.
    definitions: Vec<(TypeId, String)>,
}

impl ModuleCx<'_> {
    /// The text of the JSON Schema of `ty`.
    pub fn schema_text(&self, ty: TypeId, span: Span) -> Lower<String> {
        let root = self.asked(ty, span)?;
        let mut schema = Schema::default();
        self.note_recursive(&root, &mut Vec::new(), (&mut BTreeSet::new(), &mut schema.named), span)?;
        let body = self.schema_of(&root, &mut schema, span)?;
        let mut members = vec!["\"$schema\":\"https://json-schema.org/draft/2020-12/schema\"".to_owned()];
        members.extend(Some(body).filter(|body| !body.is_empty()));
        if !schema.definitions.is_empty() {
            let text = |(ty, body): &(TypeId, String)| format!("{}:{{{body}}}", quoted(&schema.name(*ty)));
            let definitions: Vec<String> = schema.definitions.iter().map(text).collect();
            members.push(format!("\"$defs\":{{{}}}", definitions.join(",")));
        }
        Ok(format!("{{{}}}", members.join(",")))
    }

    /// Adds to `named` the types that `asked` finds inside themselves; `open` has the ones around it.
    fn note_recursive(
        &self,
        asked: &Asked,
        open: &mut Vec<TypeId>,
        (seen, named): (&mut BTreeSet<TypeId>, &mut Vec<TypeId>),
        span: Span,
    ) -> Lower<()> {
        if open.contains(&asked.ty) {
            if !named.contains(&asked.ty) {
                named.push(asked.ty);
            }
            return Ok(());
        }
        if !seen.insert(asked.ty) {
            return Ok(());
        }
        open.push(asked.ty);
        let parts = match &asked.kind {
            Kind::List(element) => vec![*element],
            Kind::Tuple(parts) | Kind::Union(parts) => parts.clone(),
            Kind::Object(properties) => properties.iter().map(|property| property.ty).collect(),
            _ => Vec::new(),
        };
        for part in parts {
            self.note_recursive(&self.asked(part, span)?, open, (seen, named), span)?;
        }
        open.pop();
        Ok(())
    }

    /// The members of the schema of a type: a reference to its definition when it is inside itself.
    fn schema_of(&self, asked: &Asked, schema: &mut Schema, span: Span) -> Lower<String> {
        if !schema.named.contains(&asked.ty) {
            return self.schema_body(asked, schema, span);
        }
        if !schema.definitions.iter().any(|(ty, _)| *ty == asked.ty) {
            let place = schema.definitions.len();
            schema.definitions.push((asked.ty, String::new()));
            schema.definitions[place].1 = self.schema_body(asked, schema, span)?;
        }
        Ok(format!("\"$ref\":\"#/$defs/{}\"", schema.name(asked.ty)))
    }

    fn schema_body(&self, asked: &Asked, schema: &mut Schema, span: Span) -> Lower<String> {
        let refinements = &asked.refinements;
        let mut members: Vec<String> = match &asked.kind {
            Kind::Unknown => Vec::new(),
            Kind::Undefined => vec!["\"not\":{}".to_owned()],
            Kind::Null | Kind::Boolean | Kind::Text => vec![typed(shown(&asked.kind))],
            Kind::Number | Kind::Native(_) => number(&asked.kind, refinements),
            Kind::List(element) => {
                let element = self.asked(*element, span)?;
                vec![typed("array"), format!("\"items\":{{{}}}", self.schema_of(&element, schema, span)?)]
            }
            Kind::Tuple(elements) => {
                let parts = self.schemas(elements, schema, span)?;
                let size = parts.len();
                let limits = format!("\"minItems\":{size},\"maxItems\":{size}");
                vec![typed("array"), format!("\"prefixItems\":[{}]", parts.join(",")), limits]
            }
            Kind::Object(properties) => self.object_schema(properties, schema, span)?,
            Kind::Union(members) => vec![self.union_schema(members, schema, span)?],
            literal => vec![format!("\"const\":{}", literal_text(literal))],
        };
        let is_list = matches!(asked.kind, Kind::List(_));
        for (name, of_list, limit) in
            [("minLength", "minItems", refinements.min_length), ("maxLength", "maxItems", refinements.max_length)]
        {
            members.extend(limit.map(|limit| format!("\"{}\":{limit}", if is_list { of_list } else { name })));
        }
        for (name, texts) in [("pattern", &refinements.patterns), ("format", &refinements.formats)] {
            let texts: Vec<String> = texts.iter().map(|text| format!("\"{name}\":{}", quoted(named(text)))).collect();
            match texts.as_slice() {
                [] => {}
                [only] => members.push(only.clone()),
                several => members.push(format!("\"allOf\":[{{{}}}]", several.join("},{"))),
            }
        }
        Ok(members.join(","))
    }

    fn schemas(&self, types: &[TypeId], schema: &mut Schema, span: Span) -> Lower<Vec<String>> {
        let one = |ty: &TypeId| Ok(format!("{{{}}}", self.schema_of(&self.asked(*ty, span)?, schema, span)?));
        types.iter().map(one).collect()
    }

    fn object_schema(&self, properties: &[Property], schema: &mut Schema, span: Span) -> Lower<Vec<String>> {
        let types: Vec<TypeId> = properties.iter().map(|property| property.ty).collect();
        let bodies = self.schemas(&types, schema, span)?;
        let names: Vec<String> = properties.iter().map(|property| quoted(&property.name)).collect();
        let written: Vec<String> = names.iter().zip(&bodies).map(|(name, body)| format!("{name}:{body}")).collect();
        let mut required = Vec::new();
        for (property, name) in properties.iter().zip(names) {
            if !property.optional && !self.takes_undefined(property.ty) {
                required.push(name);
            }
        }
        let mut members = vec![typed("object"), format!("\"properties\":{{{}}}", written.join(","))];
        if !required.is_empty() {
            members.push(format!("\"required\":[{}]", required.join(",")));
        }
        Ok(members)
    }

    /// The schema of a union: the list of its values when they are literals. No JSON is `undefined`.
    fn union_schema(&self, types: &[TypeId], schema: &mut Schema, span: Span) -> Lower<String> {
        let mut members = types.iter().map(|ty| self.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
        members.retain(|one| one.kind != Kind::Undefined);
        if let [only] = members.as_slice() {
            return self.schema_of(only, schema, span);
        }
        if members.iter().all(|one| one.kind.is_literal() || one.kind == Kind::Null) {
            let values: Vec<String> = members.iter().map(|one| literal_text(&one.kind)).collect();
            return Ok(format!("\"enum\":[{}]", values.join(",")));
        }
        let types: Vec<TypeId> = members.iter().map(|one| one.ty).collect();
        Ok(format!("\"anyOf\":[{}]", self.schemas(&types, schema, span)?.join(",")))
    }
}

impl Schema {
    /// The name of a type that is inside itself: its place among them, which no other type has.
    fn name(&self, ty: TypeId) -> String {
        let place = self.named.iter().position(|named| *named == ty).unwrap_or_default();
        format!("type{}", place + 1)
    }
}

/// What JSON Schema calls the format `name`; a pattern is itself.
fn named(name: &str) -> &str {
    if name == "url" { "uri" } else { name }
}

fn typed(name: &str) -> String {
    format!("\"type\":\"{name}\"")
}

/// The schema of a number: an integer type has its range.
fn number(kind: &Kind, refinements: &Refinements) -> Vec<String> {
    let range = if let Kind::Native(native) = kind { native.range() } else { None };
    let is_integer = range.is_some() || refinements.integer;
    let mut members = vec![typed(if is_integer { "integer" } else { "number" })];
    let limits = [
        ("minimum", refinements.min, range.map(|(least, _)| least)),
        ("maximum", refinements.max, range.map(|(_, greatest)| greatest)),
    ];
    for (name, asked, held) in limits {
        // A limit out of the range of the type changes nothing in what the type takes, nor in what the schema does.
        let limit = asked.map(|limit| limit.to_string()).or_else(|| held.map(|limit| limit.to_string()));
        members.extend(limit.map(|limit| format!("\"{name}\":{limit}")));
    }
    members
}
