//! `lint::regex-redos`: a regular expression that can take an exponential time.

use rt_regex::{Flags, backtracks_exponentially};
use rt_std_text::dfa;
use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Callee, Expr, ExprOrSpread, Lit, TaggedTpl};
use rtc_swc::common::Spanned;

use crate::module::Module;

/// The flags a pattern of `re` may end with.
const FLAGS: &str = "dgimsuvy";

/// A pattern of the module.
struct Pattern {
    text: String,
    flags: String,
    /// Whether it is one of `rt:text`, which runs on an automaton when it can.
    is_of_text: bool,
}

impl Pattern {
    fn is_exponential(&self) -> bool {
        // A pattern with an error is a diagnostic of the compiler.
        let text = self.text.chars().map(u32::from);
        let is_slow = backtracks_exponentially(text, Flags::from(self.flags.as_str())).unwrap_or(false);
        is_slow && !(self.is_of_text && self.has_automaton())
    }

    fn has_automaton(&self) -> bool {
        dfa::compile(self.text.as_bytes(), self.flags.as_bytes()).is_ok_and(|tables| tables.is_some())
    }
}

/// The patterns of the module that the module writes whole.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for expr in &module.nodes.exprs {
        if pattern(module, expr).is_some_and(|pattern| pattern.is_exponential()) {
            let message = "the pattern can take an exponential time to fail";
            let label = "a repetition reads the same text in two ways";
            out.push(module.finding(Code::LintRegexRedos, message, expr.span(), label));
        }
    }
}

fn pattern(module: &Module<'_>, expr: &Expr) -> Option<Pattern> {
    match expr {
        Expr::Lit(Lit::Regex(regex)) => {
            Some(Pattern { text: regex.exp.to_string(), flags: regex.flags.to_string(), is_of_text: false })
        }
        Expr::New(new) if module.is_global(&new.callee, "RegExp") => written(module, new.args.as_deref()?, false),
        Expr::Call(call) => {
            let Callee::Expr(callee) = &call.callee else { return None };
            if module.is_global(callee, "RegExp") {
                return written(module, &call.args, false);
            }
            module.is_from(callee, "rt:text", "Regex.compile").then(|| written(module, &call.args, true))?
        }
        Expr::TaggedTpl(tagged) if module.is_from(&tagged.tag, "rt:text", "re") => tagged_pattern(tagged),
        _ => None,
    }
}

/// The pattern and the flags of a call, when both are constant.
fn written(module: &Module<'_>, args: &[ExprOrSpread], is_of_text: bool) -> Option<Pattern> {
    let text = module.constant_text(&args.first()?.expr)?;
    let flags = args.get(1).map_or_else(|| Some(String::new()), |flags| module.constant_text(&flags.expr))?;
    Some(Pattern { text, flags, is_of_text })
}

/// The pattern of a template of `re`, whose flags go after its last `/`.
fn tagged_pattern(tagged: &TaggedTpl) -> Option<Pattern> {
    let whole = tagged.tpl.quasis.first()?.raw.as_str();
    let split = whole.rsplit_once('/').filter(|(_, flags)| flags.chars().all(|flag| FLAGS.contains(flag)));
    let (text, flags) = split.unwrap_or((whole, ""));
    Some(Pattern { text: text.to_owned(), flags: flags.to_owned(), is_of_text: true })
}
