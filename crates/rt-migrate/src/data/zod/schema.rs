//! A schema of Zod as a type of rt: what each function of `z` and each method says of the value.

use std::collections::{BTreeSet, HashSet};

use rtc_swc::ast::{Callee, Expr, Lit, ObjectLit, Prop, PropName, PropOrSpread, Regex, Tpl, UnaryOp};

use super::ZOD;
use crate::data::facts::{Facts, Key, Origin, origin};
use crate::edits::{range, text_of};
use crate::react::values::{arguments, member, peeled};
use crate::source::Read;

/// Why a part of a schema stays as it was.
pub type Left = &'static str;

const RUNS: Left = "it runs code of the program or changes the value: declare the check with `custom` of `rt:validate`";
const NO_TYPE: Left = "`rt:validate` has no type for a part of it";
const FORMAT: Left = "`rt:validate` has not that format of a text, or takes other texts";
const NOT_WRITTEN: Left = "a limit or a value of it is not written there";
const DECIMALS: Left = "a limit without its own number needs a number without decimals: `.int()`";
const PATTERN: Left = "a pattern of rt has the flag `u`, and this regular expression is another one with it";
const APART: Left = "no field tells the objects of the union apart, and Zod takes the first one that fits";
const TRIMMED: Left = "rt takes out the white space before the other checks";
const INNER: Left = "a default inside another schema is not in a type";
const OF_FIELD: Left = "only a field of an object may be missing or have a default";
const UNKNOWN: Left = "it is not a schema that is written there";
const ELSEWHERE: Left = "a schema that it takes fields from has one that this file does not import";

/// The methods that run code or change the value.
const RUNNING: [&str; 12] = [
    "refine",
    "superRefine",
    "check",
    "transform",
    "pipe",
    "catch",
    "brand",
    "overwrite",
    "toLowerCase",
    "toUpperCase",
    "normalize",
    "slugify",
];

/// How many schemas may be one inside another.
const DEPTH: usize = 64;

/// What a schema takes.
#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    /// A type without anything inside.
    Word(&'static str),
    Text,
    Number {
        is_integer: bool,
        /// The limits that are not of the range: whether each one is its start, and its value.
        outside: Vec<(bool, i64)>,
    },
    /// One of some values, as the program writes them.
    Literals(Vec<String>),
    List(Box<Schema>),
    Tuple(Vec<Schema>),
    Union(Vec<Schema>),
    Object(Vec<Field>),
    /// Another schema of the project.
    Named(Key),
}

/// A field of an object.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Its name, as the program writes it.
    pub name: String,
    /// The comments before it.
    pub comments: String,
    pub schema: Schema,
}

/// A schema.
#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    pub base: Base,
    /// The types of `rt:validate` that it has besides its own.
    pub checks: Vec<String>,
    pub is_optional: bool,
    pub is_nullable: bool,
    /// The value when there is none, as the program writes it.
    pub default: Option<String>,
}

/// What a schema has that is not the same in rt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Note {
    Messages,
    Lengths,
    Email,
}

impl Note {
    /// What the report says of it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Messages => "its own messages are not in the type",
            Self::Lengths => "its lengths count graphemes",
            Self::Email => "`Email` is the format of `<input type=\"email\">`",
        }
    }
}

impl Schema {
    fn new(base: Base) -> Self {
        Self { base, checks: Vec::new(), is_optional: false, is_nullable: false, default: None }
    }

    /// Whether some field of it, or of what it has inside, has a default.
    fn has_default(&self) -> bool {
        self.default.is_some()
            || match &self.base {
                Base::List(own) => own.has_default(),
                Base::Tuple(all) | Base::Union(all) => all.iter().any(Self::has_default),
                Base::Object(fields) => fields.iter().any(|field| field.schema.has_default()),
                _ => false,
            }
    }

    /// The fields with a default, which only those of the object itself may have.
    pub fn defaults(&self) -> impl Iterator<Item = &Field> {
        let fields: &[Field] = if let Base::Object(fields) = &self.base { fields } else { &[] };
        fields.iter().filter(|field| field.schema.default.is_some())
    }

    /// The schemas of the project that it names.
    pub fn named<'s>(&'s self, out: &mut BTreeSet<&'s Key>) {
        match &self.base {
            Base::Named(key) => drop(out.insert(key)),
            Base::List(own) => own.named(out),
            Base::Tuple(all) | Base::Union(all) => all.iter().for_each(|own| own.named(out)),
            Base::Object(fields) => fields.iter().for_each(|field| field.schema.named(out)),
            _ => {}
        }
    }
}

/// Reads the schemas of a project.
pub struct Reader<'r, 'm> {
    pub modules: &'m [Read<'m>],
    pub facts: &'r [Facts<'m>],
}

/// What a reading finds besides the schema.
#[derive(Default)]
pub struct Found {
    pub notes: BTreeSet<Note>,
    /// The schemas whose fields it takes.
    pub taken: BTreeSet<Key>,
    depth: usize,
}

/// The integer that an expression of `text` writes.
fn integer(text: &str, expr: &Expr) -> Option<i64> {
    let own = peeled(expr);
    let is_number = |own: &Expr| matches!(own, Expr::Lit(Lit::Num(_)));
    let is_one = is_number(own) || matches!(own, Expr::Unary(own) if own.op == UnaryOp::Minus && is_number(&own.arg));
    if is_one { text_of(text, own).replace('_', "").parse().ok() } else { None }
}

/// Whether an expression is a value that is written there, with nothing of the program.
fn is_written(expr: &Expr) -> bool {
    match peeled(expr) {
        Expr::Lit(own) => !matches!(own, Lit::Regex(_)),
        Expr::Tpl(Tpl { exprs, .. }) => exprs.is_empty(),
        Expr::Unary(own) => own.op == UnaryOp::Minus && is_written(&own.arg),
        Expr::Array(own) => own.elems.iter().flatten().all(|own| own.spread.is_none() && is_written(&own.expr)),
        Expr::Object(own) => own.props.iter().all(|prop| match prop {
            PropOrSpread::Prop(prop) => matches!(prop.as_ref(), Prop::KeyValue(own) if is_written(&own.value)),
            PropOrSpread::Spread(_) => false,
        }),
        _ => false,
    }
}

/// The text of a literal type; nothing when `expr` is not the literal of one.
fn literal(text: &str, expr: &Expr) -> Option<String> {
    let own = peeled(expr);
    let is_one = match own {
        Expr::Lit(own) => matches!(own, Lit::Str(_) | Lit::Num(_) | Lit::Bool(_) | Lit::Null(_)),
        Expr::Unary(minus) => minus.op == UnaryOp::Minus && matches!(minus.arg.as_ref(), Expr::Lit(Lit::Num(_))),
        _ => false,
    };
    is_one.then(|| text_of(text, own).to_owned())
}

/// The pattern of a regular expression, as the text of a type; nothing when the flag `u` makes it another one.
fn pattern(regex: &Regex) -> Option<String> {
    let source = &*regex.exp;
    if !(regex.flags.is_empty() || &*regex.flags == "u") {
        return None;
    }
    if regex.flags.is_empty() {
        let mut chars = source.chars();
        while let Some(own) = chars.next() {
            let is_same = if own == '\\' {
                chars.next().is_some_and(|own| "dDwWsSbBnrtfv^$\\.*+?()[]{}|/".contains(own))
            } else {
                own.is_ascii()
            };
            if !is_same {
                return None;
            }
        }
    }
    Some(format!("\"{}\"", source.replace("\\/", "/").replace('\\', "\\\\").replace('"', "\\\"")))
}

/// The name of a property, as the program writes it, and the one it has.
fn named(text: &str, name: &PropName) -> Option<(String, String)> {
    let own = match name {
        PropName::Ident(own) => own.sym.to_string(),
        PropName::Str(own) => own.value.to_string_lossy().into_owned(),
        _ => return None,
    };
    Some((text_of(text, name).to_owned(), own))
}

/// The name that a written one has.
fn plain(name: &str) -> &str {
    name.trim_matches(['"', '\''])
}

/// The text between two fields, or after the last one, in what is in the line of the field before and the rest.
fn of_line(between: &str) -> (&str, &str) {
    let own = between.trim_start_matches([',', ' ', '\t']);
    let comment = own.strip_prefix("/*").and_then(|inside| inside.find("*/"));
    let start = comment.map_or(0, |length| length + "/**/".len());
    own.split_at(own[start..].find('\n').map_or(own.len(), |line| start + line))
}

/// The comments of the text between two fields.
fn comments(between: &str) -> String {
    let own = between.trim_start_matches([',', ' ']).trim();
    if own.starts_with("//") || own.starts_with("/*") { format!("{own}\n") } else { String::new() }
}

/// Whether some field has other values in each of the objects.
fn tells_apart(objects: &[Vec<Field>]) -> bool {
    let Some(first) = objects.first() else { return false };
    first.iter().any(|field| {
        let mut seen = HashSet::new();
        objects.iter().all(|fields| {
            let own = fields.iter().find(|own| plain(&own.name) == plain(&field.name));
            let Some(Field { schema: Schema { base: Base::Literals(values), is_optional: false, .. }, .. }) = own
            else {
                return false;
            };
            values.iter().all(|value| seen.insert(value.clone()))
        })
    })
}

impl Reader<'_, '_> {
    fn text(&self, file: usize) -> &str {
        self.modules[file].text
    }

    /// What `expr` calls in Zod: `z.string`, or `string` when the file imports it alone.
    pub fn function(&self, file: usize, expr: &Expr) -> Option<String> {
        let is_zod = |name: &str| match origin(self.facts, file, name) {
            Some(Origin::Package(package, own)) if ZOD.contains(&package.as_str()) => Some(own),
            _ => None,
        };
        match peeled(expr) {
            Expr::Ident(name) => is_zod(&name.sym).filter(|own| !["z", "default", "*"].contains(&own.as_str())),
            own => {
                let (object, name) = member(own)?;
                if let Expr::Ident(object) = peeled(object) {
                    let own = is_zod(&object.sym)?;
                    let is_whole = ["z", "default", "*"].contains(&own.as_str());
                    return Some(if is_whole { name } else { format!("{own}.{name}") });
                }
                self.function(file, object).map(|own| format!("{own}.{name}"))
            }
        }
    }

    /// The schema of the project that `expr` names.
    pub fn key(&self, file: usize, expr: &Expr) -> Option<Key> {
        let Expr::Ident(name) = peeled(expr) else { return None };
        match origin(self.facts, file, &name.sym)? {
            Origin::Own(key) if self.is_schema(&key) => Some(key),
            _ => None,
        }
    }

    /// Whether a constant of the project has a schema: a chain of calls that starts in `z` or in another one.
    pub fn is_schema(&self, key: &Key) -> bool {
        self.facts[key.file].consts.get(&key.name).is_some_and(|own| self.starts(key.file, own.value, DEPTH))
    }

    pub fn starts(&self, file: usize, expr: &Expr, steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return false };
        let Expr::Call(call) = peeled(expr) else { return false };
        let Callee::Expr(callee) = &call.callee else { return false };
        if let Some(name) = self.function(file, callee) {
            return name != "ZodError" && !name.starts_with("infer");
        }
        let Some((object, name)) = member(peeled(callee)) else { return false };
        if ["parse", "safeParse", "parseAsync", "safeParseAsync"].contains(&name.as_str()) {
            return false;
        }
        match peeled(object) {
            Expr::Ident(own) => match origin(self.facts, file, &own.sym) {
                Some(Origin::Own(key)) => {
                    let value = self.facts[key.file].consts.get(&key.name);
                    value.is_some_and(|own| self.starts(key.file, own.value, steps))
                }
                _ => false,
            },
            own => self.starts(file, own, steps),
        }
    }

    /// The schema of a whole value, which is always there.
    pub fn whole(&self, file: usize, expr: &Expr, found: &mut Found) -> Result<Schema, Left> {
        let own = self.schema(file, expr, found)?;
        if own.is_optional || own.default.is_some() { Err(OF_FIELD) } else { Ok(own) }
    }

    /// The schema of each value of a list, which may have a default only in its type.
    fn element(&self, file: usize, expr: &Expr, found: &mut Found) -> Result<Schema, Left> {
        let own = self.schema(file, expr, found)?;
        if own.is_optional { Err(OF_FIELD) } else { Ok(own) }
    }

    /// The schema that `expr` makes.
    pub fn schema(&self, file: usize, expr: &Expr, found: &mut Found) -> Result<Schema, Left> {
        if let Some(key) = self.key(file, expr) {
            return Ok(Schema::new(Base::Named(key)));
        }
        found.depth += 1;
        if found.depth > DEPTH {
            return Err(UNKNOWN);
        }
        let mut made = self.chained(file, expr, found)?;
        found.depth -= 1;
        if let Base::Number { is_integer, outside } = &mut made.base {
            if !*is_integer && !outside.is_empty() {
                return Err(DECIMALS);
            }
            for (is_start, limit) in std::mem::take(outside) {
                made.checks.push(if is_start { format!("Min<{}>", limit + 1) } else { format!("Max<{}>", limit - 1) });
            }
        }
        let is_inside = match &made.base {
            Base::List(own) => own.has_default(),
            Base::Tuple(all) | Base::Union(all) => all.iter().any(Schema::has_default),
            Base::Object(fields) => {
                fields.iter().any(|own| Schema { default: None, ..own.schema.clone() }.has_default())
            }
            _ => false,
        };
        if is_inside { Err(INNER) } else { Ok(made) }
    }

    /// The schema of a call, whose limits that are not of a range may still wait for `.int()`.
    fn chained(&self, file: usize, expr: &Expr, found: &mut Found) -> Result<Schema, Left> {
        let Expr::Call(call) = peeled(expr) else { return Err(UNKNOWN) };
        let Callee::Expr(callee) = &call.callee else { return Err(UNKNOWN) };
        let given = arguments(call).ok_or(NOT_WRITTEN)?;
        if let Some(name) = self.function(file, callee) {
            return self.made(file, &name, &given, found);
        }
        let (object, name) = member(peeled(callee)).ok_or(UNKNOWN)?;
        let own = if let Some(key) = self.key(file, object) {
            Schema::new(Base::Named(key))
        } else {
            self.chained(file, object, found)?
        };
        self.with(file, own, &name, &given, found)
    }

    /// The fields of an object, with those of the schema of the project that it names.
    fn fields(&self, file: usize, schema: Schema, found: &mut Found) -> Result<Vec<Field>, Left> {
        let Schema { base, is_optional: false, is_nullable: false, .. } = schema else { return Err(NO_TYPE) };
        match base {
            Base::Object(fields) => Ok(fields),
            Base::Named(key) => {
                let value = self.facts[key.file].consts[&key.name].value;
                let own = self.schema(key.file, value, found)?;
                let fields = self.fields(key.file, own, found)?;
                if key.file != file {
                    self.are_known(file, &fields)?;
                }
                found.taken.insert(key);
                Ok(fields)
            }
            _ => Err(NO_TYPE),
        }
    }

    /// Whether the file `file` has a name for each schema that `fields` name.
    fn are_known(&self, file: usize, fields: &[Field]) -> Result<(), Left> {
        let mut keys = BTreeSet::new();
        for field in fields {
            field.schema.named(&mut keys);
        }
        let has = |key: &&Key| self.local(file, key).is_some();
        if keys.iter().all(has) { Ok(()) } else { Err(ELSEWHERE) }
    }

    /// The name that a schema of the project has in the file `file`.
    pub fn local(&self, file: usize, key: &Key) -> Option<String> {
        let is_it = |name: &&String| origin(self.facts, file, name) == Some(Origin::Own(key.clone()));
        self.facts[file].names.iter().filter(is_it).min().cloned()
    }

    /// What a function of `z` makes.
    fn made(&self, file: usize, name: &str, given: &[&Expr], found: &mut Found) -> Result<Schema, Left> {
        let text = self.text(file);
        let format = |schema: Schema, name: &str, given: &[&Expr], found: &mut Found| {
            self.with(file, schema, name, given, found)
        };
        // The first arguments are of the schema, and what follows is its message.
        let takes = match name {
            "object" | "array" | "enum" | "nativeEnum" | "literal" | "tuple" | "union" => 1,
            "discriminatedUnion" => 2,
            _ => 0,
        };
        if given.len() > takes && !["email", "uuid", "iso.datetime"].contains(&name) {
            found.notes.insert(Note::Messages);
        }
        let base = match (name, given) {
            ("string", _) => Base::Text,
            ("number", _) => Base::Number { is_integer: false, outside: Vec::new() },
            ("int", _) => Base::Number { is_integer: true, outside: Vec::new() },
            ("boolean", _) => Base::Word("boolean"),
            ("null", _) => Base::Word("null"),
            ("unknown" | "any", _) => Base::Word("unknown"),
            ("email" | "uuid", _) => return format(Schema::new(Base::Text), name, given, found),
            ("iso.datetime", _) => return format(Schema::new(Base::Text), "datetime", given, found),
            ("literal" | "enum", [Expr::Array(list), ..]) => self.literals(file, list)?,
            ("literal", [value, ..]) => Base::Literals(vec![literal(text, value).ok_or(NOT_WRITTEN)?]),
            ("array", [own, ..]) => Base::List(Box::new(self.element(file, own, found)?)),
            ("tuple", [Expr::Array(list), ..]) => {
                let all = self.all(file, list, found)?;
                if all.iter().any(|own| own.is_optional) {
                    return Err(OF_FIELD);
                }
                Base::Tuple(all)
            }
            ("optional", [own]) => return Ok(Schema { is_optional: true, ..self.schema(file, own, found)? }),
            ("nullable", [own]) => return Ok(Schema { is_nullable: true, ..self.schema(file, own, found)? }),
            ("union", [Expr::Array(list), ..]) | ("discriminatedUnion", [_, Expr::Array(list), ..]) => {
                let all = self.all(file, list, found)?;
                self.union(file, all, found)?
            }
            ("object", [Expr::Object(own), ..]) => Base::Object(self.object(file, own, found)?),
            ("url" | "cuid" | "cuid2" | "ulid" | "nanoid" | "base64" | "ipv4" | "ipv6" | "jwt" | "guid", _) => {
                return Err(FORMAT);
            }
            ("preprocess" | "custom" | "instanceof" | "transform" | "pipe", _) => return Err(RUNS),
            (own, _) if own.starts_with("coerce.") => return Err(RUNS),
            (own, _) if own.starts_with("iso.") => return Err(FORMAT),
            _ => return Err(NO_TYPE),
        };
        Ok(Schema::new(base))
    }

    fn literals(&self, file: usize, list: &rtc_swc::ast::ArrayLit) -> Result<Base, Left> {
        let own = list.elems.iter().map(|own| literal(self.text(file), &own.as_ref()?.expr));
        let values = own.collect::<Option<Vec<_>>>().filter(|values| !values.is_empty());
        values.map(Base::Literals).ok_or(NOT_WRITTEN)
    }

    fn all(&self, file: usize, list: &rtc_swc::ast::ArrayLit, found: &mut Found) -> Result<Vec<Schema>, Left> {
        let own = list.elems.iter().map(|own| own.as_ref().filter(|own| own.spread.is_none()).ok_or(NOT_WRITTEN));
        own.map(|own| self.schema(file, &own?.expr, found)).collect()
    }

    /// A union, when each value is of one of its members only.
    fn union(&self, file: usize, all: Vec<Schema>, found: &mut Found) -> Result<Base, Left> {
        let mut kinds = HashSet::new();
        let mut objects = Vec::new();
        for own in &all {
            if own.is_optional {
                return Err(NO_TYPE);
            }
            let kind = match &own.base {
                Base::Literals(_) => continue,
                Base::Word("unknown") | Base::Union(_) => return Err(APART),
                Base::Word(word) => word,
                Base::Text => "string",
                Base::Number { .. } => "number",
                Base::List(_) | Base::Tuple(_) => "list",
                Base::Object(_) | Base::Named(_) => {
                    objects.push(self.fields(file, Schema { is_nullable: false, ..own.clone() }, found)?);
                    continue;
                }
            };
            if !kinds.insert(kind) {
                return Err(APART);
            }
        }
        if objects.len() > 1 && !tells_apart(&objects) { Err(APART) } else { Ok(Base::Union(all)) }
    }

    fn object(&self, file: usize, own: &ObjectLit, found: &mut Found) -> Result<Vec<Field>, Left> {
        let text = self.text(file);
        let mut fields: Vec<Field> = Vec::new();
        let mut end = range(own).start + 1;
        for prop in &own.props {
            let PropOrSpread::Prop(prop) = prop else { return Err(NOT_WRITTEN) };
            let at = range(prop.as_ref());
            let between = text.get(end..at.start).unwrap_or_default();
            let (before, rest) = of_line(between);
            let comments = match fields.last_mut().filter(|_| !rest.is_empty()) {
                Some(last) => {
                    last.comments.push_str(&comments(before));
                    comments(rest)
                }
                None => comments(between),
            };
            end = at.end;
            let (name, schema) = match prop.as_ref() {
                Prop::KeyValue(own) => {
                    let (name, _) = named(text, &own.key).ok_or(NOT_WRITTEN)?;
                    (name, self.schema(file, &own.value, found)?)
                }
                Prop::Shorthand(name) => (name.sym.to_string(), self.schema(file, &Expr::Ident(name.clone()), found)?),
                _ => return Err(NOT_WRITTEN),
            };
            fields.push(Field { name, comments, schema });
        }
        if let Some(last) = fields.last_mut() {
            last.comments.push_str(&comments(text.get(end..range(own).end - 1).unwrap_or_default()));
        }
        Ok(fields)
    }

    /// `schema` after a call of its method `name`.
    fn with(
        &self,
        file: usize,
        mut schema: Schema,
        name: &str,
        given: &[&Expr],
        found: &mut Found,
    ) -> Result<Schema, Left> {
        match (name, given) {
            ("optional", []) => schema.is_optional = true,
            ("nullable", []) => schema.is_nullable = true,
            ("nullish", []) => (schema.is_optional, schema.is_nullable) = (true, true),
            ("default", [value]) if is_written(value) => {
                // Its own default goes before the one of what it has inside, and it is no longer optional outside.
                schema.default = Some(text_of(self.text(file), *value).to_owned());
                schema.is_optional = false;
            }
            ("default" | "prefault", _) => return Err(NOT_WRITTEN),
            // Nothing of the value depends on these.
            ("describe" | "meta" | "readonly" | "strip", _) => {}
            ("array", []) if schema.is_optional => return Err(OF_FIELD),
            ("array", []) => schema = Schema::new(Base::List(Box::new(schema))),
            ("or", [other]) => {
                let other = self.schema(file, other, found)?;
                let all = match schema {
                    Schema { base: Base::Union(mut all), .. } => {
                        all.push(other);
                        all
                    }
                    own => vec![own, other],
                };
                schema = Schema::new(self.union(file, all, found)?);
            }
            ("extend" | "merge" | "partial" | "required" | "pick" | "omit", _) => {
                let fields = self.fields(file, schema, found)?;
                return Ok(Schema::new(Base::Object(self.reshaped(file, fields, name, given, found)?)));
            }
            _ => self.check(file, &mut schema, name, given, found)?,
        }
        Ok(schema)
    }

    /// The fields that `extend` and the like leave of others.
    fn reshaped(
        &self,
        file: usize,
        mut fields: Vec<Field>,
        name: &str,
        given: &[&Expr],
        found: &mut Found,
    ) -> Result<Vec<Field>, Left> {
        let chosen = || -> Result<HashSet<String>, Left> {
            let [Expr::Object(own)] = given else { return Err(NOT_WRITTEN) };
            let names = own.props.iter().map(|prop| {
                let PropOrSpread::Prop(prop) = prop else { return None };
                let Prop::KeyValue(own) = prop.as_ref() else { return None };
                named(self.text(file), &own.key).map(|(_, name)| name)
            });
            names.collect::<Option<HashSet<_>>>().ok_or(NOT_WRITTEN)
        };
        let more = match (name, given) {
            ("extend", [Expr::Object(own)]) => self.object(file, own, found)?,
            ("merge", [other]) => {
                let other = self.schema(file, other, found)?;
                self.fields(file, other, found)?
            }
            ("partial", []) => {
                // An optional default is still there when the field is not.
                if fields.iter().any(|field| field.schema.default.is_some()) {
                    return Err(INNER);
                }
                for field in &mut fields {
                    field.schema.is_optional = true;
                }
                Vec::new()
            }
            ("pick", _) => {
                let chosen = chosen()?;
                fields.retain(|field| chosen.contains(plain(&field.name)));
                Vec::new()
            }
            ("omit", _) => {
                let chosen = chosen()?;
                fields.retain(|field| !chosen.contains(plain(&field.name)));
                Vec::new()
            }
            _ => return Err(NO_TYPE),
        };
        for own in more {
            match fields.iter_mut().find(|field| plain(&field.name) == plain(&own.name)) {
                Some(field) => *field = own,
                None => fields.push(own),
            }
        }
        Ok(fields)
    }

    /// Adds the check `name` to a schema.
    fn check(
        &self,
        file: usize,
        schema: &mut Schema,
        name: &str,
        given: &[&Expr],
        found: &mut Found,
    ) -> Result<(), Left> {
        let text = self.text(file);
        let limit = given.first().and_then(|own| integer(text, own)).ok_or(NOT_WRITTEN);
        let takes = usize::from(["min", "max", "length", "regex", "gt", "gte", "lt", "lte"].contains(&name));
        let more = given.len() > takes;
        let own = match &mut schema.base {
            _ if RUNNING.contains(&name) => return Err(RUNS),
            Base::Text | Base::List(_) if ["min", "max", "length", "nonempty"].contains(&name) => {
                let limits = match name {
                    "min" => vec![("MinLength", limit?)],
                    "max" => vec![("MaxLength", limit?)],
                    "length" => vec![("MinLength", limit?), ("MaxLength", limit?)],
                    _ => vec![("MinLength", 1)],
                };
                // The empty text has no length in any way to count.
                let is_text = schema.base == Base::Text && limits.iter().any(|(_, limit)| *limit > 1);
                found.notes.extend(is_text.then_some(Note::Lengths));
                limits.iter().map(|(name, limit)| format!("{name}<{limit}>")).collect()
            }
            Base::Text if name == "datetime" => {
                let options: String = given.iter().flat_map(|own| text_of(text, *own).chars()).collect();
                let is_known = options.replace(' ', "") == "{offset:true}";
                if !is_known {
                    return Err(FORMAT);
                }
                vec!["Iso8601".to_owned()]
            }
            Base::Text => vec![of_text(name, given, schema.checks.is_empty())?],
            Base::Number { is_integer, outside } => of_number(name, limit, is_integer, outside)?.into_iter().collect(),
            _ => return Err(NO_TYPE),
        };
        found.notes.extend(more.then_some(Note::Messages));
        found.notes.extend(own.iter().any(|own| own == "Email").then_some(Note::Email));
        schema.checks.extend(own);
        Ok(())
    }
}

/// The type of a check of a text.
fn of_text(name: &str, given: &[&Expr], is_first: bool) -> Result<String, Left> {
    Ok(match name {
        "trim" if is_first => "Trim".to_owned(),
        "trim" => return Err(TRIMMED),
        "email" => "Email".to_owned(),
        "uuid" => "Uuid".to_owned(),
        "regex" => {
            let Some(Expr::Lit(Lit::Regex(own))) = given.first().map(|own| peeled(own)) else {
                return Err(NOT_WRITTEN);
            };
            format!("Pattern<{}>", pattern(own).ok_or(PATTERN)?)
        }
        _ => return Err(FORMAT),
    })
}

/// The type of a check of a number, when it does not wait for the others.
fn of_number(
    name: &str,
    limit: Result<i64, Left>,
    is_integer: &mut bool,
    outside: &mut Vec<(bool, i64)>,
) -> Result<Option<String>, Left> {
    match name {
        "min" | "gte" => return Ok(Some(format!("Min<{}>", limit?))),
        "max" | "lte" => return Ok(Some(format!("Max<{}>", limit?))),
        "nonnegative" => return Ok(Some("Min<0>".to_owned())),
        "nonpositive" => return Ok(Some("Max<0>".to_owned())),
        "int" => *is_integer = true,
        "gt" => outside.push((true, limit?)),
        "lt" => outside.push((false, limit?)),
        "positive" => outside.push((true, 0)),
        "negative" => outside.push((false, 0)),
        "finite" => {}
        _ => return Err(NO_TYPE),
    }
    Ok(None)
}
