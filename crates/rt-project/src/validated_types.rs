//! The types that the calls of `rt:validate` (048) are given: `validate::type` for one that no value can be checked
//! against, and `validate::pattern` for one with a `Pattern` that is no regular expression.

use rt_std_text::dfa;
use rtc_analysis::validated::reached;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr};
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

/// A type that a call asks a validator of.
struct Asked {
    file: usize,
    span: Span,
    ty: TypeId,
}

/// The types of the program that have no validator, in the order of their calls.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let mut types = program.types.clone();
    let mut out = Vec::new();
    for Asked { file, span, ty } in asked(program) {
        let mut report = |code: Code, message: String| out.push(Misfit { message, ..Misfit::at(code, file, span) });
        match reached(program, &mut types, ty) {
            // The code that calls the generic function gives the type.
            Err(wrong) if is_given(&types, wrong) => {}
            Err(wrong) => {
                report(Code::ValidateType, format!("no value can be validated as a `{}`", types.display(wrong)));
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
        let symbol = &program.symbols[self.names.named(callee)?];
        let is_one = FUNCTIONS.contains(&symbol.name.as_str()) && program.module(symbol.file)?.name == MODULE;
        let ty = *program.type_arguments_at(file, call.span).filter(|_| is_one)?.arguments.first()?;
        let span = call.type_args.as_ref().map_or_else(|| callee.span(), |written| written.span);
        Some(Asked { file, span, ty })
    }
}
