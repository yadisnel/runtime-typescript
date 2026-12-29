//! The types that the calls of `rt:validate` (048) and of `rt:json` (026) are given: `validate::type` for one that no
//! value can be checked against, and `validate::pattern` for one with a `Pattern` that is no regular expression.

use rt_std_text::dfa;
use rtc_analysis::validated::{Kind, reached};
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr, MemberProp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::Program;

use crate::text_names::{Misfit, Names};

/// The module with the functions, by its name in the program.
const MODULE: &str = "rt:validate/mod.ts";
/// Those that make a validator of their type argument.
const FUNCTIONS: [&str; 5] = ["validate", "tryValidate", "is", "validator", "jsonSchema"];
/// The object of `rt:json` whose functions read a text as their type argument, by its module and its name.
const JSON: (&str, &str) = ("rt:json/mod.ts", "json");
const READERS: [&str; 3] = ["parse", "tryParse", "codec"];

/// A type that a call asks a validator or a decoder of.
struct Asked {
    file: usize,
    span: Span,
    ty: TypeId,
    /// Whether the call reads a text, where a `decimal` keeps its digits.
    reads_text: bool,
}

/// The types of the program that have no validator, in the order of their calls.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let mut types = program.types.clone();
    let mut out = Vec::new();
    for Asked { file, span, ty, reads_text } in asked(program) {
        let mut report = |code: Code, message: String| out.push(Misfit { message, ..Misfit::at(code, file, span) });
        match reached(program, &mut types, ty) {
            // The code that calls the generic function gives the type.
            Err(wrong) if is_given(&types, wrong) => {}
            Err(wrong) => {
                report(Code::ValidateType, format!("no value can be validated as a `{}`", types.display(wrong)));
            }
            // A value of `JSON.parse` has its numbers rounded; `rt:json` reads them from the text.
            Ok(inside) if !reads_text && inside.iter().any(|one| one.kind == Kind::Decimal) => {
                report(Code::ValidateType, "no value can be validated as a `decimal`".to_owned());
            }
            Ok(inside) => {
                for pattern in inside.iter().flat_map(|one| &one.refinements.patterns) {
                    if dfa::compile(pattern.as_bytes(), b"u").is_err() {
                        report(Code::ValidatePattern, format!("`{pattern}` is not a regular expression"));
                    }
                }
            }
        }
    }
    out
}

/// Whether the type arguments of a generic function decide what `ty` is: its parameter, or a type computed from it.
fn is_given(types: &Interner, ty: TypeId) -> bool {
    !matches!(types.get(ty), Type::Object { .. } | Type::Tuple { .. }) && types.mentions_param(ty)
}

fn asked(program: &Program) -> Vec<Asked> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    out: &'o mut Vec<Asked>,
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
    fn call(&self, call: &CallExpr) -> Option<Asked> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let reads_text = self.reads_text(callee);
        if !reads_text && !self.is_validator(callee) {
            return None;
        }
        let ty = *program.type_arguments_at(file, call.span)?.arguments.first()?;
        let span = call.type_args.as_ref().map_or_else(|| callee.span(), |written| written.span);
        Some(Asked { file, span, ty, reads_text })
    }

    fn is_validator(&self, callee: &Expr) -> bool {
        self.home_of(callee).is_some_and(|(module, name)| module == MODULE && FUNCTIONS.contains(&name))
    }

    /// Whether `callee` is a function of `json` that reads a text.
    fn reads_text(&self, callee: &Expr) -> bool {
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = callee else { return false };
        READERS.contains(&&*name.sym) && self.home_of(obj) == Some(JSON)
    }

    /// The module that declares what `expr` names, and its name there.
    fn home_of(&self, expr: &Expr) -> Option<(&str, &str)> {
        let program = self.names.program;
        let symbol = &program.symbols[self.names.named(expr)?];
        Some((&program.module(symbol.file)?.name, &symbol.name))
    }
}
