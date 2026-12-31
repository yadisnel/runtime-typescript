//! The JSON Schema 2020-12 of a type, for the function `jsonSchema` of `rt:validate` and for the `OpenAPI`
//! document of a project, and the words that the issues of a validator have for a type.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rtc_types::intern::{Interner, Property, TypeId, well_known};
use rtc_types::ir::Program;

use crate::validated::{Asked, Classes, DATE, Kind, Refinements, asked_with};

/// Where the classes of `rt:time` are, whose objects a text of JSON writes.
const TIME: &str = "rt:time/";

/// The word for the kind of value that a type with parts, or without a single value, asks.
#[must_use]
pub fn shown(kind: &Kind) -> &'static str {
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
#[must_use]
pub fn literal_text(kind: &Kind) -> String {
    match kind {
        Kind::TextLiteral(text) => quoted(text),
        Kind::NumberLiteral(bits) => rt_jsnum::number::to_string(f64::from_bits(*bits)),
        Kind::BooleanLiteral(value) => value.to_string(),
        other => shown(other).to_owned(),
    }
}

/// `text` as a string of JSON.
#[must_use]
pub fn quoted(text: &str) -> String {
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

/// The JSON Schema of `ty`, a type without parameters.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn schema_text(program: &Program, types: &mut Interner, ty: TypeId) -> Result<String, TypeId> {
    let mut schemas = Schemas::new("#/$defs/");
    let body = schemas.members_of(program, types, ty)?;
    let mut members = vec!["\"$schema\":\"https://json-schema.org/draft/2020-12/schema\"".to_owned()];
    members.extend(Some(body).filter(|body| !body.is_empty()));
    let definitions: Vec<String> =
        schemas.definitions().map(|(name, body)| format!("{}:{{{body}}}", quoted(&name))).collect();
    if !definitions.is_empty() {
        members.push(format!("\"$defs\":{{{}}}", definitions.join(",")));
    }
    Ok(format!("{{{}}}", members.join(",")))
}

/// The schemas of the types of one document, which share the definitions of the types that are inside themselves.
#[derive(Debug)]
pub struct Schemas {
    /// What a reference to a definition has before its name.
    folder: &'static str,
    /// The types that are inside themselves, which need a name.
    named: Vec<TypeId>,
    /// The members of each named type that is ready.
    definitions: Vec<(TypeId, String)>,
}

/// What the types of a schema are looked up in.
struct Source<'s> {
    program: &'s Program,
    types: &'s mut Interner,
}

impl Source<'_> {
    fn asked(&mut self, ty: TypeId) -> Result<Asked, TypeId> {
        asked_with(self.program, self.types, ty, Classes::Taken)
    }

    /// What `toJSON` of the objects of a class gives: the text of a date or of a class of `rt:time`, and anything for the
    /// other classes.
    fn instance(&self, ty: TypeId) -> Vec<String> {
        let class = self.types.class_place(ty).map(|class| &self.program.classes[class]);
        let is_time =
            class.and_then(|class| self.program.module(class.file)).is_some_and(|module| module.name.starts_with(TIME));
        // Before the program is linked, a `Date` is an interface.
        let interface = || self.program.library_interface_in(self.types, ty).map(|(name, _)| name);
        let format = match class.map(|class| class.name.as_str()).or_else(interface) {
            Some(DATE) => Some("date-time"),
            Some("Timestamp") if is_time => Some("date-time"),
            Some("PlainDate") if is_time => Some("date"),
            // The formats of RFC 3339 have no hour without its offset, no name of a zone and no part of a second in a duration.
            _ if is_time => None,
            _ => return Vec::new(),
        };
        let format = format.map(|name| format!("\"format\":\"{name}\""));
        [typed("string")].into_iter().chain(format).collect()
    }

    fn takes_undefined(&mut self, ty: TypeId) -> Result<bool, TypeId> {
        let is_missing = |kind: &Kind| matches!(kind, Kind::Undefined | Kind::Unknown);
        let asked = self.asked(ty)?;
        let Kind::Union(members) = &asked.kind else { return Ok(is_missing(&asked.kind)) };
        Ok(members.iter().any(|member| matches!(*member, well_known::UNDEFINED | well_known::UNKNOWN)))
    }
}

impl Schemas {
    /// Those of a document whose definitions are at `folder`, a JSON pointer that ends in `/`.
    #[must_use]
    pub const fn new(folder: &'static str) -> Self {
        Self { folder, named: Vec::new(), definitions: Vec::new() }
    }

    /// The members of the schema of `ty`, without the braces around them.
    ///
    /// # Errors
    ///
    /// The type that no value can be validated against.
    pub fn members_of(&mut self, program: &Program, types: &mut Interner, ty: TypeId) -> Result<String, TypeId> {
        let mut source = Source { program, types };
        let root = source.asked(ty)?;
        self.note_recursive(&mut source, &root, &mut Vec::new(), &mut BTreeSet::new())?;
        self.schema_of(&mut source, &root)
    }

    /// The definitions of the types that are inside themselves: the name and the members of each one.
    pub fn definitions(&self) -> impl Iterator<Item = (String, &str)> {
        self.definitions.iter().map(|(ty, body)| (self.name(*ty), body.as_str()))
    }

    /// The name of a type that is inside itself: its place among them, which no other type has.
    fn name(&self, ty: TypeId) -> String {
        let place = self.named.iter().position(|named| *named == ty).unwrap_or_default();
        format!("type{}", place + 1)
    }

    /// Names the types that `asked` finds inside themselves; `open` has the ones around it.
    fn note_recursive(
        &mut self,
        source: &mut Source<'_>,
        asked: &Asked,
        open: &mut Vec<TypeId>,
        seen: &mut BTreeSet<TypeId>,
    ) -> Result<(), TypeId> {
        if open.contains(&asked.ty) {
            if !self.named.contains(&asked.ty) {
                self.named.push(asked.ty);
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
            let part = source.asked(part)?;
            self.note_recursive(source, &part, open, seen)?;
        }
        open.pop();
        Ok(())
    }

    /// The members of the schema of a type: a reference to its definition when it is inside itself.
    fn schema_of(&mut self, source: &mut Source<'_>, asked: &Asked) -> Result<String, TypeId> {
        if !self.named.contains(&asked.ty) {
            return self.schema_body(source, asked);
        }
        if !self.definitions.iter().any(|(ty, _)| *ty == asked.ty) {
            let place = self.definitions.len();
            self.definitions.push((asked.ty, String::new()));
            self.definitions[place].1 = self.schema_body(source, asked)?;
        }
        Ok(format!("\"$ref\":\"{}{}\"", self.folder, self.name(asked.ty)))
    }

    fn schema_body(&mut self, source: &mut Source<'_>, asked: &Asked) -> Result<String, TypeId> {
        let refinements = &asked.refinements;
        let mut members: Vec<String> = match &asked.kind {
            Kind::Unknown => Vec::new(),
            Kind::Undefined => vec!["\"not\":{}".to_owned()],
            Kind::Null | Kind::Boolean | Kind::Text => vec![typed(shown(&asked.kind))],
            // `toJSON` of a `decimal` gives its text.
            Kind::Decimal => vec![typed("string")],
            Kind::Instance(ty) => source.instance(*ty),
            Kind::Number | Kind::Native(_) => number(&asked.kind, refinements),
            Kind::List(element) => {
                let element = source.asked(*element)?;
                vec![typed("array"), format!("\"items\":{{{}}}", self.schema_of(source, &element)?)]
            }
            Kind::Tuple(elements) => {
                let parts = self.schemas(source, elements)?;
                let size = parts.len();
                let limits = format!("\"minItems\":{size},\"maxItems\":{size}");
                vec![typed("array"), format!("\"prefixItems\":[{}]", parts.join(",")), limits]
            }
            Kind::Object(properties) => self.object_schema(source, properties)?,
            Kind::Union(members) => vec![self.union_schema(source, members)?],
            literal => vec![format!("\"const\":{}", literal_text(literal))],
        };
        members.extend(refined(refinements, matches!(asked.kind, Kind::List(_))));
        Ok(members.join(","))
    }

    fn schemas(&mut self, source: &mut Source<'_>, types: &[TypeId]) -> Result<Vec<String>, TypeId> {
        let one = |ty: &TypeId| {
            let asked = source.asked(*ty)?;
            Ok(format!("{{{}}}", self.schema_of(source, &asked)?))
        };
        types.iter().map(one).collect()
    }

    fn object_schema(&mut self, source: &mut Source<'_>, properties: &[Property]) -> Result<Vec<String>, TypeId> {
        let types: Vec<TypeId> = properties.iter().map(|property| property.ty).collect();
        let bodies = self.schemas(source, &types)?;
        let names: Vec<String> = properties.iter().map(|property| quoted(&property.name)).collect();
        let written: Vec<String> = names.iter().zip(&bodies).map(|(name, body)| format!("{name}:{body}")).collect();
        let mut required = Vec::new();
        for (property, name) in properties.iter().zip(names) {
            if !property.optional && !source.takes_undefined(property.ty)? {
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
    fn union_schema(&mut self, source: &mut Source<'_>, types: &[TypeId]) -> Result<String, TypeId> {
        let mut members = types.iter().map(|ty| source.asked(*ty)).collect::<Result<Vec<_>, _>>()?;
        members.retain(|one| one.kind != Kind::Undefined);
        if let [only] = members.as_slice() {
            return self.schema_of(source, only);
        }
        if members.iter().all(|one| one.kind.is_literal() || one.kind == Kind::Null) {
            let values: Vec<String> = members.iter().map(|one| literal_text(&one.kind)).collect();
            return Ok(format!("\"enum\":[{}]", values.join(",")));
        }
        let types: Vec<TypeId> = members.iter().map(|one| one.ty).collect();
        Ok(format!("\"anyOf\":[{}]", self.schemas(source, &types)?.join(",")))
    }
}

/// The members that the brands of a type add to its schema.
fn refined(refinements: &Refinements, is_list: bool) -> Vec<String> {
    let mut members = Vec::new();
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
    members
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
    let (least, greatest) = range.unzip();
    // A limit out of the range of the type changes nothing in what the type takes.
    let min = refinements.min.filter(|min| least.is_none_or(|least| *min > exact(least)));
    let max = refinements.max.filter(|max| greatest.is_none_or(|greatest| *max < exact(greatest)));
    for (name, asked, held) in [("minimum", min, least), ("maximum", max, greatest)] {
        let limit = asked.map(|limit| limit.to_string()).or_else(|| held.map(|limit| limit.to_string()));
        members.extend(limit.map(|limit| format!("\"{name}\":{limit}")));
    }
    members
}

/// A limit of an integer type, or the number after it, as a `number`: exact, since it is a power of two or fits.
#[must_use]
pub fn exact(limit: i128) -> f64 {
    limit.to_string().parse().unwrap_or(f64::NAN)
}
