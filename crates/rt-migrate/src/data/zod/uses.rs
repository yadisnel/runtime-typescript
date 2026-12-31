//! Where a file uses the schemas of the project, and what each use needs in rt.

use std::collections::HashMap;
use std::ops::Range;

use rtc_swc::ast::{
    BinaryOp, CallExpr, Callee, Decl, Expr, MemberExpr, MemberProp, ModuleItem, Pat, Prop, PropOrSpread, TsEntityName,
    TsType, TsTypeQueryExpr, TsTypeRef, VarDecl,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_item, walk_pat, walk_type, walk_type_element};

use super::ZOD;
use super::schema::{Found, Left, Reader, Schema};
use crate::data::facts::{Key, Origin, origin};
use crate::edits::{range, text_of};
use crate::react::values::{arguments, member, peeled};

const VALUE: Left = "the program does something else with it than `parse`, `safeParse` and `z.infer`";
const OPTIONS: Left = "`validate` of rt has no options";
const RESULT: Left =
    "of what `safeParse` gives, only `success`, `data` and the messages of `error.issues` are the same in rt";
const ERROR: Left = "of a `ZodError`, only the messages of its `issues` are the same in rt";
const OTHER: Left = "it uses something of Zod that `rt:validate` does not have";

/// The names of what an error of Zod has and that of rt does not, and those of the functions that read it.
const OF_ERROR: [&str; 8] =
    ["errors", "flatten", "flattenError", "format", "formErrors", "path", "prettifyError", "treeifyError"];

/// The schema that a call validates with.
pub enum Target {
    Named(Key),
    Written(Box<(Schema, Found)>),
}

/// How a call validates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Parse,
    Safe,
    /// Only whether the value is right.
    Is,
}

/// A use of a schema.
pub enum Use {
    /// A call: the place of what it calls, and the one of the whole expression that takes its place.
    Call { target: Target, how: How, callee: Range<usize>, whole: Range<usize>, end: usize },
    /// `z.infer<typeof User>`; whether it is the type of what goes in.
    Infer { key: Key, at: Range<usize>, is_input: bool },
    /// A name that rt has another one for.
    Name { at: Range<usize>, text: &'static str },
    /// The class of the errors.
    Error { at: Range<usize> },
    /// A variable with the body of the request, which only a validation reads.
    Body { at: usize },
    /// One of a schema, or of Zod, that rt has nothing for.
    Left { key: Option<Key>, why: Left },
}

/// The uses in an item of a file.
pub fn uses(reader: &Reader<'_, '_>, file: usize, item: &ModuleItem) -> Vec<Use> {
    let results = Results::of(reader, file, item);
    let mut own = Uses { reader, file, results, checked: Vec::new(), out: Vec::new() };
    own.item(item);
    let mut bodies = Bodies { names: &own.checked, said: HashMap::new(), found: Vec::new() };
    bodies.item(item);
    let only = bodies.found.iter().filter(|(name, _)| bodies.said.get(name) == Some(&1));
    own.out.extend(only.map(|(_, at)| Use::Body { at: *at }));
    let has_error = own.out.iter().any(|own| matches!(own, Use::Error { .. }));
    let text = text_of(reader.modules[file].text, item);
    if has_error && crate::source::names(text).any(|name| OF_ERROR.contains(&name)) {
        own.out.push(Use::Left { key: None, why: ERROR });
    }
    own.out
}

/// The validation that an expression is, with its object and its name.
fn validation(call: &CallExpr) -> Option<(&Expr, String)> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let (object, name) = member(peeled(callee))?;
    ["parse", "safeParse", "parseAsync", "safeParseAsync"].contains(&name.as_str()).then_some((object, name))
}

/// The variables with what `safeParse` gives, and whether each one is only read in the ways that rt has too.
#[derive(Default)]
struct Results(HashMap<String, usize>);

impl Results {
    fn of(reader: &Reader<'_, '_>, file: usize, item: &ModuleItem) -> Self {
        struct Named(HashMap<String, usize>);
        impl<'v> Visit<'v> for Named {
            fn pat(&mut self, pat: &'v Pat) {
                if let Pat::Ident(name) = pat
                    && let Some(count) = self.0.get_mut(&*name.sym)
                {
                    *count += 1;
                }
                walk_pat(self, pat);
            }
        }
        struct Calls<'r, 'a, 'b>(&'r Reader<'a, 'b>, usize, HashMap<String, usize>);
        impl<'v> Visit<'v> for Calls<'_, '_, '_> {
            fn decl(&mut self, decl: &'v Decl) {
                if let Decl::Var(own) = decl
                    && let Some(name) = result(self.0, self.1, own)
                {
                    self.2.insert(name, 0);
                }
                walk_decl(self, decl);
            }
        }
        let mut calls = Calls(reader, file, HashMap::new());
        calls.item(item);
        let mut named = Named(calls.2);
        named.item(item);
        Self(named.0)
    }

    fn has(&self, expr: &Expr) -> bool {
        matches!(peeled(expr), Expr::Ident(name) if self.0.contains_key(&*name.sym))
    }
}

/// The name of the variable of a declaration of what `safeParse` gives.
fn result(reader: &Reader<'_, '_>, file: usize, own: &VarDecl) -> Option<String> {
    let [declarator] = own.decls.as_slice() else { return None };
    let Pat::Ident(name) = &declarator.name else { return None };
    let Expr::Call(call) = crate::react::values::awaited(declarator.init.as_deref()?) else { return None };
    let (object, how) = validation(call)?;
    let is_schema = reader.key(file, object).is_some() || reader.starts(file, object, 64);
    (is_schema && how.starts_with("safeParse")).then(|| name.sym.to_string())
}

/// The variables with the body of the request among `names`, and how many times the code says each name.
struct Bodies<'n> {
    names: &'n [String],
    said: HashMap<String, usize>,
    found: Vec<(String, usize)>,
}

impl<'v> Visit<'v> for Bodies<'_> {
    fn decl(&mut self, decl: &'v Decl) {
        if let Decl::Var(own) = decl {
            for declarator in &own.decls {
                let Pat::Ident(name) = &declarator.name else { continue };
                let value = declarator.init.as_deref().map(crate::react::values::awaited);
                let is_body = value.is_some_and(|value| match value {
                    Expr::Member(own) => matches!(&own.prop, MemberProp::Ident(name) if &*name.sym == "body"),
                    Expr::Call(_) => crate::react::values::method(value).is_some_and(|(_, name, _)| name == "json"),
                    _ => false,
                });
                if is_body && name.type_ann.is_none() && self.names.iter().any(|own| **own == *name.sym) {
                    self.found.push((name.sym.to_string(), range(name).end));
                }
            }
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'v Expr) {
        if let Expr::Ident(name) = expr {
            *self.said.entry(name.sym.to_string()).or_default() += 1;
        }
        walk_expr(self, expr);
    }
}

struct Uses<'r, 'a, 'b> {
    reader: &'r Reader<'a, 'b>,
    file: usize,
    results: Results,
    /// The variables that a validation checks.
    checked: Vec<String>,
    out: Vec<Use>,
}

impl Uses<'_, '_, '_> {
    fn left(&mut self, key: Option<Key>, why: Left) {
        self.out.push(Use::Left { key, why });
    }

    /// The schema of the object of a validation.
    fn target(&mut self, object: &Expr) -> Option<Target> {
        if let Some(key) = self.reader.key(self.file, object) {
            return Some(Target::Named(key));
        }
        if !self.reader.starts(self.file, object, 64) {
            return None;
        }
        let mut found = Found::default();
        match self.reader.schema(self.file, object, &mut found) {
            Ok(schema) => Some(Target::Written(Box::new((schema, found)))),
            Err(why) => {
                self.left(None, why);
                None
            }
        }
    }

    /// Notes a call that validates; whether `expr` is one.
    fn call(&mut self, call: &CallExpr, whole: Range<usize>, is_only_asked: bool) -> bool {
        let Some((object, name)) = validation(call) else { return false };
        let before = self.out.len();
        let Some(target) = self.target(object) else { return self.out.len() > before };
        let how = match (name.starts_with("safeParse"), is_only_asked) {
            (true, true) => How::Is,
            (true, false) => How::Safe,
            _ => How::Parse,
        };
        if arguments(call).is_none_or(|given| given.len() != 1) {
            let key = if let Target::Named(key) = target { Some(key) } else { None };
            self.left(key, OPTIONS);
            return true;
        }
        let Callee::Expr(callee) = &call.callee else { return false };
        if let Expr::Ident(name) = peeled(&call.args[0].expr) {
            self.checked.push(name.sym.to_string());
        }
        self.out.push(Use::Call { target, how, callee: range(callee.as_ref()), whole, end: range(call).end });
        true
    }

    /// `name.success` and the like of a variable with what `safeParse` gives.
    fn read(&mut self, own: &MemberExpr) -> bool {
        if !self.results.has(&own.obj) {
            return false;
        }
        let MemberProp::Ident(name) = &own.prop else { return false };
        let text = match &*name.sym {
            "success" => "ok",
            "data" => "value",
            // The rest of an error is looked at where it is read.
            _ => return false,
        };
        self.out.push(Use::Name { at: range(name), text });
        true
    }

    /// `read.error.issues`, alone or with the messages of its issues.
    fn issues(&mut self, expr: &Expr) -> bool {
        let Some((object, name)) = member(expr) else { return false };
        let Some((result, error)) = member(peeled(object)) else { return false };
        if !self.results.has(result) || error != "error" {
            return false;
        }
        if !["issues", "message"].contains(&name.as_str()) {
            self.left(None, RESULT);
        }
        true
    }

    /// The name that a type has in Zod.
    fn zod_type(&self, name: &TsEntityName) -> Option<String> {
        let of = |name: &str| match origin(self.reader.facts, self.file, name) {
            Some(Origin::Package(package, own)) if ZOD.contains(&package.as_str()) => Some(own),
            _ => None,
        };
        match name {
            TsEntityName::Ident(name) => of(&name.sym),
            TsEntityName::TsQualifiedName(own) => {
                let TsEntityName::Ident(left) = &own.left else { return None };
                of(&left.sym).map(|_| own.right.sym.to_string())
            }
        }
    }

    /// The schema of `typeof User`.
    fn queried(&self, ty: &TsType) -> Option<Key> {
        let TsType::TsTypeQuery(query) = ty else { return None };
        let TsTypeQueryExpr::TsEntityName(TsEntityName::Ident(name)) = &query.expr_name else { return None };
        self.reader.key(self.file, &Expr::Ident(name.clone()))
    }

    fn inferred(&mut self, name: &str, given: Option<&TsType>, at: Range<usize>) {
        match (name, given.and_then(|own| self.queried(own))) {
            ("infer" | "output" | "TypeOf", Some(key)) => self.out.push(Use::Infer { key, at, is_input: false }),
            ("input", Some(key)) => self.out.push(Use::Infer { key, at, is_input: true }),
            ("ZodError", _) => self.out.push(Use::Error { at }),
            (_, key) => self.left(key, OTHER),
        }
    }

    fn reference(&mut self, own: &TsTypeRef) -> bool {
        let Some(name) = self.zod_type(&own.type_name) else { return false };
        let given = own.type_params.as_deref().and_then(|own| own.params.first());
        self.inferred(&name, given.map(AsRef::as_ref), range(own));
        true
    }
}

impl<'v> Visit<'v> for Uses<'_, '_, '_> {
    fn item(&mut self, item: &'v ModuleItem) {
        walk_item(self, item);
    }

    fn decl(&mut self, decl: &'v Decl) {
        if let Decl::TsInterface(own) = decl {
            for parent in &own.extends {
                let given = parent.type_args.as_deref();
                if let Some(name) = self.reader.function(self.file, &parent.expr) {
                    let first = given.and_then(|own| own.params.first());
                    self.inferred(&name, first.map(AsRef::as_ref), range(parent));
                } else {
                    given.into_iter().flat_map(|own| &own.params).for_each(|own| self.ts_type(own));
                }
            }
            return own.body.body.iter().for_each(|own| walk_type_element(self, own));
        }
        if let Decl::Var(own) = decl
            && let [declarator] = own.decls.as_slice()
            && let Some(Expr::Call(call)) = declarator.init.as_deref().map(crate::react::values::awaited)
            && let Some((_, how)) = validation(call)
            && how.starts_with("safeParse")
            && !matches!(&declarator.name, Pat::Ident(name) if self.results.0.get(&*name.sym) == Some(&1))
        {
            // Two variables with a name, or the names of its fields.
            self.left(None, RESULT);
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'v Expr) {
        let given = |own: &'v CallExpr| own.args.iter().map(|own| own.expr.as_ref());
        match expr {
            Expr::Call(own) if self.call(own, range(expr), false) => {
                return given(own).for_each(|own| self.expr(own));
            }
            Expr::Member(own) => {
                if let Expr::Call(call) = peeled(&own.obj)
                    && matches!(&own.prop, MemberProp::Ident(name) if &*name.sym == "success")
                    && self.call(call, range(expr), true)
                {
                    return given(call).for_each(|own| self.expr(own));
                }
                if self.read(own) || self.issues(expr) {
                    return;
                }
            }
            Expr::Bin(own) if own.op == BinaryOp::InstanceOf => {
                if self.reader.function(self.file, &own.right).is_some_and(|name| name == "ZodError") {
                    self.out.push(Use::Error { at: range(own.right.as_ref()) });
                    return self.expr(&own.left);
                }
            }
            Expr::Object(own) => {
                for prop in &own.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::Shorthand(name) = prop.as_ref() else { continue };
                    self.name(&Expr::Ident(name.clone()));
                }
            }
            Expr::Ident(_) => self.name(expr),
            _ => {}
        }
        if self.reader.function(self.file, expr).is_some() {
            return self.left(None, OTHER);
        }
        walk_expr(self, expr);
    }

    fn ts_type(&mut self, ty: &'v TsType) {
        if let TsType::TsTypeRef(own) = ty
            && self.reference(own)
        {
            return;
        }
        if let Some(key) = self.queried(ty) {
            self.left(Some(key), VALUE);
        }
        walk_type(self, ty);
    }
}

impl Uses<'_, '_, '_> {
    /// Notes a name that is of a schema, or of what `safeParse` gives, in a place where rt has nothing for it.
    fn name(&mut self, expr: &Expr) {
        if let Some(key) = self.reader.key(self.file, expr) {
            self.left(Some(key), VALUE);
        } else if self.results.has(expr) {
            self.left(None, RESULT);
        }
    }
}
