//! `textDocument/completion`: the names that fit where the cursor is.
//!
//! The text being written is not a program yet (`tile.`), so the server checks it with a name of its own under the
//! cursor, and asks what could be in the place of that name.

use rt_json_core::Value;
use rt_lint::names::Kind;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Edit, Span};
use rtc_swc::ast::{Expr, Ident, MemberProp, Prop, PropName, PropOrSpread};
use rtc_syntax::walk::{self, Visit};
use rtc_types::intern::{Access, Property, Type, TypeId, is_signature_key};

use crate::exports::{exports, import, specifier};
use crate::handlers::navigation::position;
use crate::handlers::{UriOf, text_edit};
use crate::language::{Asked, Checked};
use crate::message::object;
use crate::names::{Unit, Units};
use crate::server::Refusal;

/// The name the server puts under the cursor.
const HERE: &str = "rt__here";

/// The `CompletionItemKind` of the protocol.
const METHOD: i64 = 2;
const FUNCTION: i64 = 3;
const FIELD: i64 = 5;
const VARIABLE: i64 = 6;
const CLASS: i64 = 7;
const INTERFACE: i64 = 8;
const MODULE: i64 = 9;

/// The parameter of a function of `std/lang/` that takes the receiver of its member.
const RECEIVER: &str = "(self:";

/// Something that fits.
struct Item {
    name: String,
    kind: i64,
    /// Its type, or the file it comes from.
    detail: Option<String>,
    /// The import it needs.
    import: Option<Edit>,
}

impl Item {
    fn new(name: impl Into<String>, kind: i64) -> Self {
        Self { name: name.into(), kind, detail: None, import: None }
    }

    /// The `CompletionItem`; what needs an import comes after the names that are there.
    fn written(self, index: &LineIndex<'_>) -> Value {
        let order = format!("{}{}", u8::from(self.import.is_some()), self.name);
        let edits = self.import.map(|edit| {
            let edit = text_edit(index, (edit.span.start, edit.span.end), &edit.text);
            ("additionalTextEdits", Value::Array(vec![edit]))
        });
        let detail = self.detail.map(|detail| ("detail", detail.into()));
        let own = [("label", self.name.into()), ("kind", self.kind.into()), ("sortText", order.into())];
        object(own.into_iter().chain(detail).chain(edits))
    }
}

/// Where the name of the server is in the program.
enum Spot<'a> {
    /// The member of a value.
    Member(&'a Expr),
    /// A name by itself.
    Name(&'a Ident),
    /// A key of an object literal, which has these.
    Key(&'a rtc_swc::ast::ObjectLit),
}

#[derive(Default)]
struct Find<'a>(Option<Spot<'a>>);

impl<'a> Visit<'a> for Find<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Member(member) if matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == HERE) => {
                self.0 = Some(Spot::Member(&member.obj));
            }
            Expr::Ident(ident) if &*ident.sym == HERE => self.0 = Some(Spot::Name(ident)),
            Expr::Object(object) => {
                let is_here = |prop: &PropOrSpread| match prop {
                    PropOrSpread::Prop(prop) => matches!(prop.as_ref(), Prop::Shorthand(name) if &*name.sym == HERE),
                    PropOrSpread::Spread(_) => false,
                };
                if object.props.iter().any(is_here) {
                    self.0 = Some(Spot::Key(object));
                }
            }
            _ => {}
        }
        walk::walk_expr(self, expr);
    }

    fn ts_type(&mut self, ty: &'a rtc_swc::ast::TsType) {
        if let rtc_swc::ast::TsType::TsTypeRef(reference) = ty
            && let rtc_swc::ast::TsEntityName::Ident(ident) = &reference.type_name
            && &*ident.sym == HERE
        {
            self.0 = Some(Spot::Name(ident));
        }
        walk::walk_type(self, ty);
    }
}

/// The bytes of the name that a cursor is on or after.
fn word(text: &str, offset: u32) -> (u32, u32) {
    let fits = |c: &char| c.is_alphanumeric() || *c == '_' || *c == '$';
    let (before, after) = text.split_at(offset as usize);
    let size = |chars: &mut dyn Iterator<Item = char>| {
        u32::try_from(chars.take_while(fits).map(char::len_utf8).sum::<usize>()).unwrap_or(0)
    };
    (offset - size(&mut before.chars().rev()), offset + size(&mut after.chars()))
}

/// The members that the language core has for the values of a type.
fn of_core(ty: &Type) -> Vec<Item> {
    let module = match ty {
        Type::Array { .. } | Type::Tuple { .. } => "rt:lang/array.ts",
        Type::String | Type::StringLiteral(_) => "rt:lang/string.ts",
        _ => return Vec::new(),
    };
    let functions = rtc_types::text_of(module).split("\nexport function ").skip(1);
    // The first parameter may be in the line after the name.
    let methods = functions.filter_map(|text| {
        let name = text.split(['<', '(']).next()?;
        let head: String = text.split('{').next()?.split_whitespace().collect();
        head.contains(RECEIVER).then(|| Item::new(name, METHOD))
    });
    methods.chain([Item::new("length", FIELD)]).collect()
}

/// The members of a value: those of every type it may be.
fn members(project: &Checked, ty: TypeId) -> Vec<Item> {
    let Some(analysis) = &project.analysis else { return Vec::new() };
    let types = &analysis.checked.program.types;
    let of = |ty: TypeId| {
        let body = match types.get(ty) {
            Type::Instance { generic, .. } => types.generic_body(*generic),
            _ => ty,
        };
        let open = |property: &Property| property.access == Access::Public && !is_signature_key(&property.name);
        let own = types.declared_properties(body).into_iter().filter(open).map(|property| {
            let is_method = matches!(types.get(property.ty), Type::Object { calls, .. } if !calls.is_empty());
            let detail = Some(types.display(property.ty));
            Item { detail, ..Item::new(property.name, if is_method { METHOD } else { FIELD }) }
        });
        own.chain(of_core(types.get(body))).collect::<Vec<Item>>()
    };
    let nullish = |ty: &TypeId| matches!(types.get(*ty), Type::Undefined | Type::Null);
    let mut each = types.members(ty).into_iter().filter(|ty| !nullish(ty)).map(of);
    let first = each.next().unwrap_or_default();
    each.fold(first, |kept, other| {
        kept.into_iter().filter(|item| other.iter().any(|one| one.name == item.name)).collect()
    })
}

/// The names a module exports, for `shapes.` after `import * as shapes`.
fn of_module(project: &Checked, units: &Units<'_>, unit: &Unit<'_>, object: &Expr) -> Option<Vec<Item>> {
    let Expr::Ident(ident) = object else { return None };
    let Kind::Import { module, name: None } = unit.names.binding(ident)?.kind else { return None };
    let path = &project.paths[units.0.get(unit.imports.get(module)?)?.source];
    let own = exports(project).into_iter().filter(|export| export.path == *path);
    Some(own.map(|export| Item::new(export.name, if export.is_type { INTERFACE } else { VARIABLE })).collect())
}

/// The names that a place sees, and those that an import would bring.
fn names(project: &Checked, unit: &Unit<'_>, ident: &Ident) -> Vec<Item> {
    let scope = unit.names.unresolved.get(&ident.span.lo.0).copied().unwrap_or(0);
    let kind = |kind: &Kind<'_>| match kind {
        Kind::Function => FUNCTION,
        Kind::Class => CLASS,
        Kind::Type => INTERFACE,
        Kind::Import { name: None, .. } => MODULE,
        Kind::Variable(_) | Kind::Parameter { .. } | Kind::Caught | Kind::Import { .. } => VARIABLE,
    };
    let mut found: Vec<Item> = Vec::new();
    for binding in unit.names.visible(scope) {
        if binding.name != HERE {
            found.push(Item::new(binding.name, kind(&binding.kind)));
        }
    }
    let own = &project.paths[unit.source];
    for export in exports(project) {
        if export.path == *own || found.iter().any(|item| item.name == export.name && item.import.is_none()) {
            continue;
        }
        let Some(from) = specifier(own, &export.path) else { continue };
        let edit = import(unit.ast, unit.source, &export, &from);
        let kind = if export.is_type { INTERFACE } else { VARIABLE };
        found.push(Item { detail: Some(from), import: Some(edit), ..Item::new(export.name, kind) });
    }
    found
}

/// The keys that an object literal does not have yet.
fn keys(project: &Checked, unit: &Unit<'_>, object: &rtc_swc::ast::ObjectLit) -> Vec<Item> {
    let has = |name: &str| {
        object.props.iter().any(|prop| match prop {
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::Shorthand(ident) => &*ident.sym == name,
                Prop::KeyValue(pair) => matches!(&pair.key, PropName::Ident(key) if &*key.sym == name),
                _ => false,
            },
            PropOrSpread::Spread(_) => false,
        })
    };
    let analysis = project.analysis.as_ref();
    let ty = analysis.and_then(|analysis| analysis.checked.program.context_of(unit.file, object.span));
    ty.map(|ty| members(project, ty)).unwrap_or_default().into_iter().filter(|item| !has(&item.name)).collect()
}

/// `textDocument/completion`.
///
/// # Errors
///
/// When the parameters have no position.
pub fn answer(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let offset = position(asked, params)?;
    let text = &asked.project.sources[asked.source].text;
    let (start, end) = word(text, offset);
    let edit = Edit { span: Span { file: asked.source, start, end }, text: HERE.to_owned() };
    let found = asked.project.with(&[edit]).and_then(|with| {
        let source = with.source(&asked.project.paths[asked.source])?;
        let units = Units::of(with.analysis.as_ref()?);
        let unit = units.0.get(&source)?;
        let mut find = Find::default();
        walk::walk_module(&mut find, unit.ast);
        let mut items = match find.0? {
            Spot::Member(object) => of_module(&with, &units, unit, object).or_else(|| {
                let ty = with.analysis.as_ref()?.checked.program.type_of(unit.file, object)?;
                Some(members(&with, ty))
            })?,
            Spot::Name(ident) => names(&with, unit, ident),
            Spot::Key(object) => {
                let name = object.props.iter().find_map(|prop| match prop {
                    PropOrSpread::Prop(prop) => match prop.as_ref() {
                        Prop::Shorthand(ident) if &*ident.sym == HERE => Some(ident),
                        _ => None,
                    },
                    PropOrSpread::Spread(_) => None,
                })?;
                let mut keys = keys(&with, unit, object);
                keys.extend(names(&with, unit, name).into_iter().filter(|item| item.import.is_none()));
                keys
            }
        };
        // What the import moves is before the name of the server, or it is moved by its length.
        let size = u32::try_from(HERE.len()).unwrap_or(0);
        let back = |byte: u32| if byte > start { (byte + (end - start)).saturating_sub(size) } else { byte };
        for edit in items.iter_mut().filter_map(|item| item.import.as_mut()) {
            (edit.span.start, edit.span.end) = (back(edit.span.start), back(edit.span.end));
        }
        Some(items)
    });
    let index = LineIndex::new(text);
    let mut items = found.unwrap_or_default();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items.dedup_by(|a, b| a.name == b.name && a.detail == b.detail);
    Ok(Value::Array(items.into_iter().map(|item| item.written(&index)).collect()))
}
