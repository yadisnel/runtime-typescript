//! The templates of `re` of `rt:text` (025 FR-003), the literals of `RegExp` (019 FR-011) and those of `URLPattern`
//! (021 FR-004). The compiler makes the automaton of each pattern that has one, and the program gives its tables to the
//! runtime the first time that the pattern runs in a core.

use rt_std_text::dfa;
use rt_std_text::regex::split_template;
use rt_std_web::url_pattern::{Component, Init, Input, compile, is_case_ignored};
use rtc_ir::{Op, Type};
use rtc_swc::ast::{Expr, ExprOrSpread, Lit, NewExpr, ObjectLit, Prop, PropName, PropOrSpread, Tpl};

use crate::context::FunctionCx;

/// The module and the name of the tag.
const MODULE: &str = "rt:text/regex.ts";
const TAG: &str = "re";
/// Those of the class.
const REGEXP_MODULE: &str = "rt:lang/regexp.ts";
const REGEXP: &str = "RegExp";
const URL_PATTERN_MODULE: &str = "rt:web/url_pattern.ts";
const URL_PATTERN: &str = "URLPattern";

fn literal_text(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Lit(Lit::Str(text)) => text.value.as_str(),
        _ => None,
    }
}

/// The name and the value of a property of a literal, when it is written as `name: value`.
fn literal_property(prop: &PropOrSpread) -> Option<(&str, &Expr)> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    let Prop::KeyValue(pair) = prop.as_ref() else { return None };
    let PropName::Ident(name) = &pair.key else { return None };
    Some((&*name.sym, &*pair.value))
}

/// The name and the value of each property of `object`, when it has nothing else.
fn literal_properties(object: &ObjectLit) -> Option<Vec<(&str, &Expr)>> {
    object.props.iter().map(literal_property).collect()
}

/// The parts of a pattern that a literal has.
fn literal_parts(object: &ObjectLit) -> Option<Init> {
    let mut init = Init::default();
    for (name, value) in literal_properties(object)? {
        init.set(Component::named(name)?, literal_text(value)?.to_owned());
    }
    Some(init)
}

/// Whether the options of a pattern say to ignore the case, when they are a literal.
fn ignores_case(options: &Expr) -> Option<bool> {
    let Expr::Object(object) = options else { return None };
    let mut ignores = false;
    for (name, value) in literal_properties(object)? {
        match (name, value) {
            ("ignoreCase", Expr::Lit(Lit::Bool(value))) => ignores = value.value,
            _ => return None,
        }
    }
    Some(ignores)
}

/// The regular expression of each part of the pattern that `args` give, with its flags, when all of them are literals. A
/// wrong pattern has none: the program throws when it makes it.
fn url_patterns(args: &[ExprOrSpread]) -> Option<Vec<(String, &'static str)>> {
    if args.iter().any(|arg| arg.spread.is_some()) {
        return None;
    }
    let (first, rest) = args.split_first()?;
    let (base, options) = match rest {
        [] => (None, None),
        [one] => literal_text(&one.expr).map_or((None, Some(one)), |base| (Some(base), None)),
        [base, options] => (Some(literal_text(&base.expr)?), Some(options)),
        _ => return None,
    };
    let ignores = options.map_or(Some(false), |options| ignores_case(&options.expr))?;
    let parts = match &*first.expr {
        Expr::Object(object) if base.is_none() => compile(Input::Init(&literal_parts(object)?)),
        text => compile(Input::Text(literal_text(text)?, base)),
    };
    let flags = |component| if ignores && is_case_ignored(component) { "vi" } else { "v" };
    let parts = Component::ALL.into_iter().zip(parts.ok()?);
    Some(parts.map(|(component, part)| (part.regex, flags(component))).collect())
}

impl FunctionCx<'_, '_> {
    /// Gives the runtime the automaton of `template` when `tag` is `re`.
    pub fn keep_automaton(&mut self, tag: &Expr, template: &Tpl) {
        let ([text], true) = (template.quasis.as_slice(), self.is_of_module(tag, (TAG, MODULE))) else { return };
        let (source, flags) = split_template(&text.raw);
        self.known_automaton(source, flags);
    }

    /// Gives the runtime the automaton of the pattern of `new`, when it is one of `RegExp` with its texts written, or
    /// those of the parts of a `URLPattern`.
    pub fn keep_literal(&mut self, new: &NewExpr) {
        if self.is_of_module(&new.callee, (URL_PATTERN, URL_PATTERN_MODULE)) {
            let mut parts = url_patterns(new.args.as_deref().unwrap_or_default()).unwrap_or_default();
            parts.sort_unstable();
            parts.dedup();
            for (regex, flags) in parts {
                self.known_automaton(&regex, flags);
            }
            return;
        }
        if !self.is_of_module(&new.callee, (REGEXP, REGEXP_MODULE)) {
            return;
        }
        let texts = new.args.iter().flatten().map(|arg| match &*arg.expr {
            Expr::Lit(Lit::Str(text)) if arg.spread.is_none() => text.value.as_str(),
            _ => None,
        });
        match texts.collect::<Option<Vec<_>>>().as_deref() {
            Some([source]) => self.known_automaton(source, ""),
            Some([source, flags]) => self.known_automaton(source, flags),
            _ => {}
        }
    }

    /// Gives the runtime the automaton of the pattern `source`.
    pub fn known_automaton(&mut self, source: &str, flags: &str) {
        // The checker reported a wrong pattern, and one without an automaton uses the other engine.
        let Ok(Some(tables)) = dfa::compile(source.as_bytes(), flags.as_bytes()) else { return };
        let (source, flags) = (self.string(source), self.string(flags));
        let tables = self.body.emit(Op::Bytesconst(tables), Type::Ptr);
        self.call_runtime("rt_regex_known", vec![source, flags, tables]);
    }

    /// Whether `expr` is the `name` of a `module` of the toolchain.
    fn is_of_module(&self, expr: &Expr, (name, module): (&str, &str)) -> bool {
        let program = self.cx.program();
        let Some(symbol) = self.cx.named(expr).map(|symbol| &program.symbols[symbol]) else { return false };
        symbol.name == name && program.module(symbol.file).is_some_and(|of| of.name == module)
    }
}
