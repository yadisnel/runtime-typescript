//! `textDocument/completion`: the names that fit where the cursor is.
//!
//! The text being written is not a program yet (`tile.`), so the server checks it with a name of its own under the
//! cursor, and asks what could be in the place of that name.

use rt_json_core::Value;
use rt_lint::names::Kind;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Edit, Span};
use rtc_resolve::routes::Route;
use rtc_swc::ast::{
    CallExpr, Callee, Expr, Ident, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXElement, JSXElementName,
    JSXOpeningElement, Lit, MemberProp, Prop, PropName, PropOrSpread, Str,
};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::FileKind;
use rtc_syntax::walk::{self, Visit};
use rtc_types::intern::{Access, Property, Type, TypeId, is_signature_key};

use crate::exports::{exports, import, specifier};
use crate::handlers::navigation::position;
use crate::handlers::{UriOf, bytes_of, messages, text_edit};
use crate::language::{Asked, Checked};
use crate::message::object;
use crate::names::{Unit, Units};
use crate::server::Refusal;

/// The name the server puts under the cursor, in capitals so that as a tag it is a component.
const HERE: &str = "Rt__here";
/// What closes the tag that is being written.
const CLOSED: &str = " />";
/// The prop that what is inside a tag gives.
const CHILDREN: &str = "children";

/// The `CompletionItemKind` of the protocol.
const METHOD: i64 = 2;
const FUNCTION: i64 = 3;
const FIELD: i64 = 5;
const VARIABLE: i64 = 6;
const CLASS: i64 = 7;
const INTERFACE: i64 = 8;
const MODULE: i64 = 9;
const PATH: i64 = 17;
const CONSTANT: i64 = 21;

/// The method of the context of a request that takes a path, and the type of that context.
const REDIRECT: (&str, &str) = ("redirect", "Ctx");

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
    /// The bytes that it takes the place of, when they are not those of a name.
    whole: Option<(u32, u32)>,
}

impl Item {
    fn new(name: impl Into<String>, kind: i64) -> Self {
        Self { name: name.into(), kind, detail: None, import: None, whole: None }
    }

    /// The `CompletionItem`; what needs an import comes after the names that are there.
    fn written(self, index: &LineIndex<'_>) -> Value {
        let order = format!("{}{}", u8::from(self.import.is_some()), self.name);
        let edits = self.import.map(|edit| {
            let edit = text_edit(index, (edit.span.start, edit.span.end), &edit.text);
            ("additionalTextEdits", Value::Array(vec![edit]))
        });
        let detail = self.detail.map(|detail| ("detail", detail.into()));
        let whole = self.whole.map(|bytes| ("textEdit", text_edit(index, bytes, &self.name)));
        let own = [("label", self.name.into()), ("kind", self.kind.into()), ("sortText", order.into())];
        object(own.into_iter().chain(detail).chain(edits).chain(whole))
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
    /// The path that a method of a value takes.
    Path(&'a Expr, &'a Str),
    /// The first argument of a call of a function, which is a text.
    Text(&'a Expr, &'a Str),
    /// The name of a tag.
    Tag(&'a Ident),
    /// An attribute of a tag, which has these.
    Attribute(&'a JSXOpeningElement),
}

/// The name of an attribute.
fn attribute(attribute: &JSXAttrOrSpread) -> Option<&str> {
    match attribute {
        JSXAttrOrSpread::JSXAttr(JSXAttr { name: JSXAttrName::Ident(name), .. }) => Some(&name.sym),
        _ => None,
    }
}

/// What a call takes, like the path of `ctx.redirect("/path")`, when the name of the server is in its first text.
fn text(call: &CallExpr) -> Option<Spot<'_>> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let Expr::Lit(Lit::Str(text)) = call.args.first()?.expr.as_ref() else { return None };
    if !text.value.as_str().is_some_and(|text| text.contains(HERE)) {
        return None;
    }
    Some(match callee.as_ref() {
        Expr::Member(member) if matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == REDIRECT.0) => {
            Spot::Path(&member.obj, text)
        }
        callee => Spot::Text(callee, text),
    })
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
            Expr::Call(call) => self.0 = text(call).or(self.0.take()),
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

    fn jsx(&mut self, element: &'a JSXElement) {
        let tag = &element.opening;
        match &tag.name {
            JSXElementName::Ident(name) if &*name.sym == HERE => self.0 = Some(Spot::Tag(name)),
            _ if tag.attrs.iter().any(|one| attribute(one) == Some(HERE)) => self.0 = Some(Spot::Attribute(tag)),
            _ => {}
        }
        walk::walk_jsx(self, element);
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
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => "rt:lang/string.ts",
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

/// The paths of the pages and the endpoints of the project, each in the place of the text of `path`.
fn paths(project: &Checked, unit: &Unit<'_>, object: &Expr, path: &Str) -> Option<Vec<Item>> {
    let program = &project.analysis.as_ref()?.checked.program;
    let ty = program.types.display(program.type_of(unit.file, object)?);
    if ty.split('<').next() != Some(REDIRECT.1) {
        return None;
    }
    let whole = inside(path);
    let item = |route: Route| Item { detail: Some(route.file), whole, ..Item::new(route.pattern, PATH) };
    Some(project.routes().into_iter().map(item).collect())
}

/// The bytes of a text between its quotes.
fn inside(text: &Str) -> Option<(u32, u32)> {
    let bytes = bytes_of(text);
    Some((u32::try_from(bytes.start + 1).ok()?, u32::try_from(bytes.end - 1).ok()?))
}

/// The texts that a function takes, each in the place of `text`.
fn literals(project: &Checked, unit: &Unit<'_>, callee: &Expr, text: &Str) -> Option<Vec<Item>> {
    let texts = messages::texts(&project.analysis.as_ref()?.checked.program, unit.file, callee)?;
    let whole = inside(text);
    Some(texts.into_iter().map(|name| Item { whole, ..Item::new(name, CONSTANT) }).collect())
}

/// The components that a tag may name.
fn components(project: &Checked, unit: &Unit<'_>, tag: &Ident) -> Vec<Item> {
    let is_component =
        |item: &Item| item.name.starts_with(char::is_uppercase) && matches!(item.kind, FUNCTION | VARIABLE);
    names(project, unit, tag).into_iter().filter(is_component).collect()
}

/// The props of a component that its tag does not have yet.
fn props(project: &Checked, unit: &Unit<'_>, tag: &JSXOpeningElement) -> Option<Vec<Item>> {
    let JSXElementName::Ident(name) = &tag.name else { return None };
    let program = &project.analysis.as_ref()?.checked.program;
    let component = program.type_of(unit.file, &Expr::Ident(name.clone()))?;
    let Type::Object { calls, .. } = program.types.get(component) else { return None };
    let is_new = |item: &Item| item.name != CHILDREN && !tag.attrs.iter().any(|one| attribute(one) == Some(&item.name));
    Some(members(project, calls.first()?.params.first()?.ty).into_iter().filter(is_new).collect())
}

/// What fits in the place of the name that an edit writes; none when the program does not have it.
fn found(asked: Asked<'_>, edit: &Edit) -> Option<Vec<Item>> {
    let with = asked.project.alone(edit)?;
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
        Spot::Path(object, path) => paths(&with, unit, object, path)?,
        Spot::Text(callee, text) => literals(&with, unit, callee, text)?,
        Spot::Tag(name) => components(&with, unit, name),
        Spot::Attribute(tag) => props(&with, unit, tag)?,
    };
    // What the import moves is before the name of the server, or it is moved by its length.
    let (start, end) = (edit.span.start, edit.span.end);
    let size = u32::try_from(edit.text.len()).unwrap_or(0);
    let back = |byte: u32| if byte > start { (byte + (end - start)).saturating_sub(size) } else { byte };
    for edit in items.iter_mut().filter_map(|item| item.import.as_mut()) {
        (edit.span.start, edit.span.end) = (back(edit.span.start), back(edit.span.end));
    }
    for bytes in items.iter_mut().filter_map(|item| item.whole.as_mut()) {
        bytes.1 = back(bytes.1);
    }
    Some(items)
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
    let with = |text: String| found(asked, &Edit { span: Span { file: asked.source, start, end }, text });
    // A tag that is being written has no end yet, and the program does not parse without it.
    let has_tags = classify(&asked.project.paths[asked.source]) == ModuleKind::Source(FileKind::Tsx);
    let found = with(HERE.to_owned()).or_else(|| has_tags.then(|| with([HERE, CLOSED].concat()))?);
    let index = LineIndex::new(text);
    let mut items = found.unwrap_or_default();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items.dedup_by(|a, b| a.name == b.name && a.detail == b.detail);
    Ok(Value::Array(items.into_iter().map(|item| item.written(&index)).collect()))
}
