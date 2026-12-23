//! The templates of `re` of `rt:text` (025 FR-003). The compiler makes the automaton of each pattern that has one, and
//! the program gives its tables to the runtime the first time that the template runs in a core.

use rt_std_text::dfa;
use rt_std_text::regex::split_template;
use rtc_ir::{Op, Type};
use rtc_swc::ast::{Expr, Tpl};

use crate::context::FunctionCx;

/// The module and the name of the tag.
const MODULE: &str = "rt:text/regex.ts";
const TAG: &str = "re";

impl FunctionCx<'_, '_> {
    /// Gives the runtime the automaton of `template` when `tag` is `re`.
    pub fn keep_automaton(&mut self, tag: &Expr, template: &Tpl) {
        let ([text], true) = (template.quasis.as_slice(), self.is_tag_of_patterns(tag)) else { return };
        let (source, flags) = split_template(&text.raw);
        self.known_automaton(source, flags);
    }

    /// Gives the runtime the automaton of the pattern `source`.
    pub fn known_automaton(&mut self, source: &str, flags: &str) {
        // The checker reported a wrong pattern, and one without an automaton uses the other engine.
        let Ok(Some(tables)) = dfa::compile(source.as_bytes(), flags.as_bytes()) else { return };
        let (source, flags) = (self.string(source), self.string(flags));
        let tables = self.body.emit(Op::Bytesconst(tables), Type::Ptr);
        self.call_runtime("rt_regex_known", vec![source, flags, tables]);
    }

    fn is_tag_of_patterns(&self, tag: &Expr) -> bool {
        let program = self.cx.program();
        let Some(symbol) = self.cx.named(tag).map(|symbol| &program.symbols[symbol]) else { return false };
        symbol.name == TAG && program.module(symbol.file).is_some_and(|module| module.name == MODULE)
    }
}
