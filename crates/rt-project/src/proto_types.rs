//! `encoding::proto`: a text of `protobuf.schema` of `rt:encoding` that is no schema of proto3 or that is
//! not known when the program is checked, and a type of a message that has not its fields. The build reads the text that
//! `comptime` gives, so `rt check` says nothing of it.

use std::collections::BTreeSet;

use rtc_analysis::model::{Model, Node};
use rtc_analysis::proto::{self, Field, Label, Schema, calls::is_schema, parse};
use rtc_analysis::templates::known_text;
use rtc_analysis::validated::{Classes, Kind, asked_with};
use rtc_comptime::find::{Site, find};
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, Lit};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::well_known::UNDEFINED;
use rtc_types::intern::{Interner, TypeId};
use rtc_types::ir::{Program, SymbolId};

use crate::comptime_calls::{TextOf, is_named};
use crate::text_names::{Misfit, Names};
use crate::validated_types::is_packed;

/// A call of `protobuf.schema`.
struct Call {
    node: Node,
    file: usize,
    /// Where its type argument is, or the function when it has none.
    of_type: Span,
    of_text: Span,
    /// Whether the text is written there as it is, between two quotes: an error is then at its place.
    is_written: bool,
    /// The text of the schema, when it is known.
    text: Option<String>,
    /// The constant that holds it, or the call that gives it.
    source: Source,
    ty: TypeId,
}

/// Where a text that is not known comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Named(Option<SymbolId>),
    Given(Node),
}

/// The fields of the message of the call `node` of `protobuf.schema`, whose file is `text`, as the program has them.
///
/// # Errors
///
/// What is wrong in the text or in the type of the message.
pub fn described(program: &Program, node: Node, text: &str) -> Result<String, String> {
    let Some(call) = calls(program).into_iter().find(|call| call.node == node) else {
        return Err("the type of the message is not known".to_owned());
    };
    let schema = parse(text).map_err(|error| {
        let line = text.as_bytes().iter().take(error.at).filter(|byte| **byte == b'\n').count() + 1;
        format!("{} (line {line} of the schema)", error.message)
    })?;
    let message = fitted(program, &mut program.types.clone(), &schema, call.ty)?;
    Ok(schema.described(message))
}

/// The message of `schema` that the type `ty` is.
fn fitted(program: &Program, types: &mut Interner, schema: &Schema, ty: TypeId) -> Result<usize, String> {
    let name = types.display(ty);
    let message = schema.message_of(&name).ok_or_else(|| format!("the schema has no message `{name}`"))?;
    Matcher { program, types, schema, seen: BTreeSet::new() }.message(message, ty)?;
    Ok(message)
}

/// The schemas that are wrong, in the order of the program, whose files have the texts of `text_of`.
pub(crate) fn misfits(checked: &mut Checked, text_of: TextOf<'_>) -> Vec<Misfit> {
    let program = &checked.program;
    let mut types = program.types.clone();
    let mut out = Vec::new();
    let calls = calls(program);
    let may_be_built = calls.iter().any(|call| call.text.is_none()) && is_named(program, text_of);
    let sites = if may_be_built { built(program) } else { Vec::new() };
    for call in calls {
        if call.text.is_none() && sites.contains(&call.source) {
            continue;
        }
        let of_text = Misfit::at(Code::EncodingProto, call.file, call.of_text);
        let Some(text) = &call.text else {
            let message = "the text of the schema is not known when the program is checked".to_owned();
            out.push(Misfit { message, ..of_text });
            continue;
        };
        let schema = match parse(text) {
            Ok(schema) => schema,
            Err(error) => {
                let start = of_text.at.start + 1 + u32::try_from(error.at).unwrap_or(0);
                let at = if call.is_written { start..start + 1 } else { of_text.at.clone() };
                out.push(Misfit { at, message: error.message, ..of_text });
                continue;
            }
        };
        let of_type = Misfit::at(Code::EncodingProto, call.file, call.of_type);
        if let Err(message) = fitted(program, &mut types, &schema, call.ty) {
            out.push(Misfit { message, ..of_type });
        }
    }
    out
}

/// The calls of `comptime` and the constants that hold what they give.
fn built(program: &Program) -> Vec<Source> {
    let sites = find(&Model::new(program));
    let named = |site: &Site<'_>| site.constant.map(|constant| Source::Named(Some(constant)));
    sites.iter().flat_map(|site| [Some(Source::Given(site.node)), named(site)]).flatten().collect()
}

/// Compares the messages of a schema with the types of a program. The errors are what a report says.
struct Matcher<'a> {
    program: &'a Program,
    types: &'a mut Interner,
    schema: &'a Schema,
    seen: BTreeSet<(usize, TypeId)>,
}

impl Matcher<'_> {
    fn message(&mut self, place: usize, ty: TypeId) -> Result<(), String> {
        if !self.seen.insert((place, ty)) {
            return Ok(());
        }
        let message = &self.schema.messages[place];
        let shown = self.types.display(ty);
        let Ok(Kind::Object(properties)) = self.kind(ty) else {
            return Err(format!("`{shown}` is no object type, and `{}` is a message", message.name));
        };
        let names: BTreeSet<&str> = message.fields.iter().map(|field| field.json_name.as_str()).collect();
        if let Some(other) = properties.iter().find(|property| !names.contains(property.name.as_str())) {
            return Err(format!("`{}` has no field for the property `{}` of `{shown}`", message.name, other.name));
        }
        for field in &message.fields {
            let Some(property) = properties.iter().find(|property| property.name == field.json_name) else {
                return Err(format!("`{shown}` has no property for the field `{}` of `{}`", field.name, message.name));
            };
            let may_be_none = property.optional || self.types.members(property.ty).contains(&UNDEFINED);
            if has_presence(field) && !may_be_none {
                return Err(format!(
                    "`{}` of `{shown}` is not optional, and the field may have no value",
                    property.name
                ));
            }
            if !self.field(field, property.ty)? {
                let is = self.types.display(property.ty);
                return Err(format!("`{}` of `{shown}` is `{is}`, which is not the type of its field", property.name));
            }
        }
        Ok(())
    }

    fn kind(&mut self, ty: TypeId) -> Result<Kind, TypeId> {
        asked_with(self.program, self.types, ty, Classes::Taken).map(|asked| asked.kind)
    }

    fn field(&mut self, field: &Field, ty: TypeId) -> Result<bool, String> {
        match (&field.label, &field.kind) {
            (_, proto::Kind::Map(key, value)) => {
                let Some(entry) = self.element(ty) else { return Ok(false) };
                let Ok(Kind::Tuple(pair)) = self.kind(entry) else { return Ok(false) };
                let [first, second] = pair[..] else { return Ok(false) };
                Ok(self.value(key, first)? && self.value(value, second)?)
            }
            (Label::Repeated { .. }, kind) => match self.element(ty) {
                Some(element) => self.value(kind, element),
                None => Ok(false),
            },
            (_, kind) => self.value(kind, ty),
        }
    }

    fn element(&mut self, ty: TypeId) -> Option<TypeId> {
        match self.kind(ty) {
            Ok(Kind::List(element)) => Some(element),
            _ => None,
        }
    }

    /// Whether every value of the type `ty` is one of the type `kind` of the schema.
    fn value(&mut self, kind: &proto::Kind, ty: TypeId) -> Result<bool, String> {
        use proto::Kind as Proto;
        let Ok(found) = self.kind(ty) else { return Ok(false) };
        Ok(match (kind, found) {
            (_, Kind::Union(members)) => {
                for member in members {
                    if member != UNDEFINED && !self.value(kind, member)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Proto::Message(place), Kind::Object(_)) => {
                self.message(*place, ty)?;
                true
            }
            (Proto::Bytes, Kind::Instance(ty)) => is_packed(self.program, ty) && self.types.display(ty) == "Bytes",
            (Proto::String, Kind::Text | Kind::TextLiteral(_))
            | (Proto::Bool, Kind::Boolean | Kind::BooleanLiteral(_))
            | (Proto::Double | Proto::Float, Kind::Number) => true,
            (Proto::Double | Proto::Float, Kind::Native(native)) => !native.is_integer(),
            (Proto::String | Proto::Bool | Proto::Bytes | Proto::Message(_) | Proto::Double | Proto::Float, _) => false,
            (_, Kind::Number | Kind::NumberLiteral(_)) => true,
            (_, Kind::Native(native)) => native.is_integer(),
            _ => false,
        })
    }
}

/// Whether a message may have no value for the field.
fn has_presence(field: &Field) -> bool {
    match field.label {
        Label::Optional | Label::OneOf(_) => true,
        Label::One => matches!(field.kind, proto::Kind::Message(_)),
        Label::Repeated { .. } => false,
    }
}

fn calls(program: &Program) -> Vec<Call> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    out: &'o mut Vec<Call>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            self.out.extend(self.call(call));
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn call(&self, call: &CallExpr) -> Option<Call> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        self.names.named(callee).filter(|symbol| is_schema(program, &program.symbols[*symbol]))?;
        let source = call.args.first()?;
        let text = known_text(program, file, &source.expr).filter(|_| source.spread.is_none());
        let is_written = match &*source.expr {
            Expr::Lit(Lit::Str(text)) => !text.raw.as_ref().is_some_and(|raw| raw.contains('\\')),
            Expr::Tpl(template) => !template.quasis.iter().any(|part| part.raw.contains('\\')),
            _ => false,
        };
        let from = match &*source.expr {
            Expr::Call(given) => Source::Given(Node::new(file, given.span)),
            other => Source::Named(self.names.named(other)),
        };
        Some(Call {
            node: Node::new(file, call.span),
            file,
            source: from,
            of_type: call.type_args.as_ref().map_or_else(|| callee.span(), |written| written.span),
            of_text: source.expr.span(),
            is_written,
            text,
            ty: *program.type_arguments_at(file, call.span)?.arguments.first()?,
        })
    }
}
