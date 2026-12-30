//! A decorated field, or an `accessor`.

use std::fmt::Write as _;

use rtc_swc::ast::Class;

use super::class::{Names, Rewriter, Start, find};
use super::member::{Kind, Member};
use crate::binder::offset;

impl Rewriter<'_, '_> {
    /// A field or an `accessor`: its decorators see and change its initial value, and those of an `accessor` its
    /// functions. `waiting` is what the next field of an object runs before its value.
    pub(super) fn field(
        &mut self,
        member: &Member<'_>,
        ast: &Class,
        (class, names): (&str, Names),
        start: &mut Start,
        waiting: &mut Option<String>,
    ) {
        self.decorators_away(member.decorators);
        let ty = self.field_type(member, ast);
        let (this, seen) = (self.this(member, class), self.types.text(&ty));
        let (initializers, later) = (names.initializers(), names.later());
        let _ = write!(start.fields, "static {later}: $Later<{this}> = []; ");
        let context = self.context(member, (class, &later), &ty, None);
        let is_accessor = member.kind == Kind::Accessor;
        let (get, set) = (names.given(), names.setter());
        let (first, taken) = if is_accessor {
            let taken = format!(
                "if ($given !== undefined) {{ if ($given.get !== undefined) {class}.{get} = $given.get; if ($given.set !== undefined) {class}.{set} = $given.set; if ($given.init !== undefined) {class}.{initializers}.unshift($given.init); }}"
            );
            (format!("{{ get: {class}.{get}, set: {class}.{set} }}"), taken)
        } else {
            let taken = format!("if ($given !== undefined) {class}.{initializers}.unshift($given);");
            ("undefined".to_owned(), taken)
        };
        let of = names.0.to_string();
        let decorators = self.evaluated(member.decorators, &of, (&first, &context), &mut start.evaluated);
        let (calls, is_changed) = self.calls(decorators, (&first, &context), &taken);
        let turn = if is_accessor { usize::from(!member.is_static) } else { 2 + usize::from(!member.is_static) };
        start.applied[turn].push_str(&calls);
        if is_changed {
            let _ = write!(start.fields, "static {initializers}: ((this: {this}, value: {seen}) => {seen})[] = []; ");
        }
        if is_accessor {
            self.accessor(member, (class, names), (&this, &ty, is_changed), start);
        } else if member.is_readonly {
            self.written_again(member, &ty);
        }
        self.initial(member, (class, names), is_changed.then_some(ty.as_str()), waiting);
    }

    /// A read-only field, which its decorators may write.
    fn written_again(&mut self, member: &Member<'_>, ty: &str) {
        let last = member.decorators.last().map_or(offset(member.span.lo), |last| offset(last.span.hi));
        let key = offset(member.key_span.lo);
        let at = last + find(&self.text[last as usize..key as usize], "readonly");
        self.edits.remove((at, at + 8));
        if member.annotation.is_none() {
            let end = offset(member.key_span.hi);
            self.edits.insert(end, &format!(": {ty}"), end);
        }
    }

    /// The storage and the functions of an `accessor`.
    fn accessor(
        &mut self,
        member: &Member<'_>,
        (class, names): (&str, Names),
        (this, ty, is_changed): (&str, &str, bool),
        start: &mut Start,
    ) {
        let (own, get, set) = (names.own(), names.given(), names.setter());
        // Only the class has its private static members, not those that extend it.
        let of = if member.is_static { class } else { "this" };
        let (seen, back) = (self.types.text(ty), self.types.back(ty));
        let last = member.decorators.last().map_or(offset(member.span.lo), |last| offset(last.span.hi));
        let key = (offset(member.key_span.lo), offset(member.key_span.hi));
        let words = self.text[last as usize..key.0 as usize].replace("accessor", "");
        let annotation = if member.annotation.is_none() { format!(": {ty}") } else { String::new() };
        let fixed = if member.is_static { "static " } else { "" };
        self.edits.replace((last, key.1), &format!(" {fixed}{own}{annotation}"), key.0);
        let _ = write!(
            start.fields,
            "static {get} = function (this: {this}): {seen} {{ return {of}.{own}; }}; static {set} = function (this: {this}, v: {seen}): void {{ {of}.{own} = v; }}; "
        );
        let name = self.text_of(member.key_span).to_owned();
        let (read, write) = if is_changed {
            (format!("{class}.{get}.call(this){back}"), format!("{class}.{set}.call(this, v)"))
        } else {
            (format!("{of}.{own}"), format!("{of}.{own} = v"))
        };
        let text = format!(" {words}get {name}(): {ty} {{ return {read}; }} {words}set {name}(v: {ty}) {{ {write}; }}");
        self.edits.insert(offset(member.span.hi), &text, key.0);
    }

    /// The initial value of a field, which its decorators may change, and what runs after it. `changed` is its type when
    /// they do.
    fn initial(
        &mut self,
        member: &Member<'_>,
        (class, names): (&str, Names),
        changed: Option<&str>,
        waiting: &mut Option<String>,
    ) {
        let is_changed = changed.is_some();
        let this = if member.is_static { class } else { "this" };
        let run = format!("$extra({this}, {class}.{})", names.later());
        if member.value.is_none() && !is_changed && !member.is_static {
            // Nothing runs for a field without a value, which its type may need: what waits for it waits for the next.
            *waiting = Some(waiting.take().map_or_else(|| run.clone(), |before| format!("({before}, {run})")));
            return;
        }
        let before = if member.is_static { None } else { waiting.take() };
        let (mut open, mut close) = (String::new(), String::new());
        if let Some(before) = before {
            let _ = write!(open, "({before}, ");
            close.push(')');
        }
        if let Some(ty) = changed {
            let _ = write!(open, "$init({this}, {class}.{}, ", names.initializers());
            close = format!("){}{close}", self.types.back(ty));
        }
        if let Some(value) = member.value {
            self.around(value, &format!("{open}("), &format!("){close}"));
        } else if !open.is_empty() {
            let at = member.annotation.map_or(offset(member.key_span.hi), |ty| offset(ty.span.hi));
            self.edits.insert(at, &format!(" = {open}undefined{close}"), at);
        }
        if member.is_static {
            let end = offset(member.span.hi);
            self.edits.insert(end, &format!("; static {{ {run}; }}"), end);
        } else {
            *waiting = Some(run);
        }
    }
}
