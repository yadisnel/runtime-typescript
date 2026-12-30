//! A decorated method, getter or setter.

use std::fmt::Write as _;

use rtc_swc::ast::{Function, PropName};

use super::class::{Names, OF_CLASS, OF_OBJECTS, Rewriter, Start, is_reserved};
use super::erased::uses_object;
use super::member::{Kind, Member, MemberKey};
use super::types::Passed;
use crate::binder::offset;

/// The parts of the text of a member that the functions written for it share.
struct Parts {
    /// Its type parameters, its parameters and its result.
    generic: String,
    declared: String,
    ret: String,
    /// Its parameters and its result for the decorators.
    seen: (String, String),
    /// What gives back its type to the result of one of them.
    back: String,
    /// The arguments that pass its parameters on, and what goes before them after another argument.
    given: String,
    comma: &'static str,
}

impl Rewriter<'_, '_> {
    /// A method, a getter or a setter: its code goes to a private member, and what its decorators give is called in its
    /// place.
    pub(super) fn method(&mut self, member: &Member<'_>, (class, names): (&str, Names), start: &mut Start) {
        let Some(function) = member.function else { return };
        self.decorators_away(member.decorators);
        // A static member names no type parameter of the class.
        let is_free = (member.is_static || !self.types.is_generic) && !uses_object(function, self.text_of(member.span));
        let parts = self.parts(function);
        let given = names.given();
        let code = own_code(member, class, (names, is_free), &parts);
        let this = self.this(member, class);
        let shown = match member.key {
            MemberKey::Public(PropName::Ident(name)) if member.kind == Kind::Method => name.sym.as_str(),
            _ => "",
        };
        let shown = if is_reserved(shown) || shown == class { "" } else { shown };
        let Parts { generic, declared, seen, back, ret, given: passed, comma } = &parts;
        let _ = write!(
            start.fields,
            "static {given} = function {shown}(this: {this}{comma}{}){} {{ {code} }}; ",
            seen.0, seen.1
        );
        let later = if member.is_static { OF_CLASS } else { OF_OBJECTS };
        let ty = self.setter_type(function);
        let is_generic = function.type_params.is_some();
        let called = is_generic.then(|| (format!("({}){}", seen.0, seen.1), passed.as_str()));
        let context = self.context(member, (class, later), &ty, called);
        let first = format!("{class}.{given}");
        let of = names.0.to_string();
        let decorators = self.evaluated(member.decorators, &of, (&first, &context), &mut start.evaluated);
        let taken = format!("if ($given !== undefined) {class}.{given} = $given;");
        let (calls, is_replaced) = self.calls(decorators, (&first, &context), &taken);
        start.applied[usize::from(!member.is_static)].push_str(&calls);
        let code = match (is_replaced, member.kind) {
            (false, _) => code,
            (true, Kind::Setter) => format!("{class}.{given}.call(this{comma}{passed});"),
            (true, _) => format!("return {class}.{given}.call(this{comma}{passed}){back};"),
        };
        let key = self.text_of(member.key_span).to_owned();
        let called = format!("{key}{generic}({declared}){ret} {{ {code} }}");
        self.moved(member, function, (names, is_free), &called);
    }

    /// Writes the member that is called before its code, which gets its private name and is static when it `is_free` of
    /// the object. The member goes first because its overloads, if it has any, are just before.
    fn moved(&mut self, member: &Member<'_>, function: &Function, (names, is_free): (Names, bool), called: &str) {
        let last = member.decorators.last().map_or(offset(member.span.lo), |last| offset(last.span.hi));
        let key = (offset(member.key_span.lo), offset(member.key_span.hi));
        let words = self.text[last as usize..key.0 as usize].replace("async", "").replace('*', "");
        let word = match (member.kind, function.is_async, function.is_generator) {
            (Kind::Getter, ..) => "get ",
            (Kind::Setter, ..) => "set ",
            (_, true, true) => "async *",
            (_, true, false) => "async ",
            (_, false, true) => "*",
            _ => "",
        };
        let fixed = if member.is_static || is_free { "static " } else { "" };
        let text = format!(" {words}{called} {fixed}{word}{}", names.own());
        self.edits.replace((last, key.1), &text, key.0);
        let shown = member.shown(self.text_of(member.key_span));
        self.edits.named(names.own(), shown);
    }

    fn parts(&mut self, function: &Function) -> Parts {
        let passed = self.passed(function);
        let list = |of: fn(&Passed) -> &str| passed.iter().map(of).collect::<Vec<_>>().join(", ");
        let (declared, given) = (list(|one| &one.declared), list(|one| &one.given));
        let ret = function.return_type.as_ref().map(|ty| self.text_of(ty.span).to_owned()).unwrap_or_default();
        let ret = if ret.is_empty() || ret.starts_with(':') { ret } else { format!(": {ret}") };
        let generic = function.type_params.as_ref().map(|ty| self.text_of(ty.span).to_owned()).unwrap_or_default();
        let types = self.erased_within(function);
        let back = types.back(ret.trim_start_matches(':').trim());
        let seen = (types.text(&declared), types.text(&ret));
        Parts { generic, declared, ret, seen, back, given, comma: if passed.is_empty() { "" } else { ", " } }
    }
}

/// The code that calls the member as it was written; one that `is_free` of the object is static.
fn own_code(member: &Member<'_>, class: &str, (names, is_free): (Names, bool), parts: &Parts) -> String {
    let (own, Parts { given, comma, .. }) = (names.own(), parts);
    // Only the class has its private static members, not those that extend it.
    let of = if member.is_static || is_free { class } else { "this" };
    match member.kind {
        Kind::Getter => format!("return {of}.{own};"),
        Kind::Setter => format!("{of}.{own} = {given};"),
        _ if is_free => format!("return {class}.{own}({given});"),
        _ if member.is_static => format!("return {class}.{own}.call(this{comma}{given});"),
        _ => format!("return this.{own}({given});"),
    }
}
