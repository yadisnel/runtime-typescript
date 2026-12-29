//! The templates of `re` of `rt:text` (025 FR-003) and the literals of `RegExp` (019 FR-011). The compiler makes the automaton of each pattern that has one, and
//! the program gives its tables to the runtime the first time that the pattern runs in a core.

use rt_std_text::dfa;
use rt_std_text::regex::split_template;
use rtc_ir::{Op, Type};
use rtc_swc::ast::{Expr, Lit, NewExpr, Tpl};

use crate::context::FunctionCx;

/// The module and the name of the tag.
const MODULE: &str = "rt:text/regex.ts";
const TAG: &str = "re";
/// Those of the class.
const REGEXP_MODULE: &str = "rt:lang/regexp.ts";
const REGEXP: &str = "RegExp";

impl FunctionCx<'_, '_> {
    /// Gives the runtime the automaton of `template` when `tag` is `re`.
    pub fn keep_automaton(&mut self, tag: &Expr, template: &Tpl) {
        let ([text], true) = (template.quasis.as_slice(), self.is_of_module(tag, (TAG, MODULE))) else { return };
        let (source, flags) = split_template(&text.raw);
        self.known_automaton(source, flags);
    }

    /// Gives the runtime the automaton of the pattern of `new`, when it is one of `RegExp` with its texts written.
    pub fn keep_literal(&mut self, new: &NewExpr) {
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
