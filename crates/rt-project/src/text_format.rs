//! `text::format-args` (025 FR-002): a template of `format` or `formatTo` of `rt:text` that is known when the program
//! is checked, against the arguments of its call.

use rt_std_text::format::{Argument, Invalid, NUMBER_KINDS, Part, Placeholder, parts};
use rtc_analysis::templates;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Interner, TypeId};
use rtc_types::ir::{Program, SymbolId};

use crate::text_names::{Field, Misfit, Names, field, is_no_number};

/// A call with its template.
struct Call {
    /// What it is reported as, without its message.
    place: Misfit,
    template: String,
    /// The types of the arguments, up to the first one that is spread.
    arguments: Vec<TypeId>,
    has_spread: bool,
}

/// The calls whose template does not fit their arguments, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let calls = calls(&checked.program);
    let types = &mut checked.program.types;
    let mut out = Vec::new();
    for call in calls {
        let messages = match parts(&call.template) {
            Err(Invalid::Brace(_)) => vec!["a brace of the template has no pair; `{{` and `}}` are a brace".to_owned()],
            Err(Invalid::Spec(at)) => vec![format!("`{}` is not a specifier of a format", &call.template[at])],
            Ok(found) => {
                let placeholders = found.iter().filter_map(|part| match part {
                    Part::Value(placeholder) => Some(placeholder),
                    Part::Text(_) => None,
                });
                placeholders.filter_map(|one| problem(types, &call, one)).collect()
            }
        };
        out.extend(messages.into_iter().map(|message| Misfit { message, ..call.place.clone() }));
    }
    out
}

/// What is wrong with a placeholder of the template of `call`.
fn problem(types: &mut Interner, call: &Call, placeholder: &Placeholder) -> Option<String> {
    let ty = match &placeholder.argument {
        Argument::At(place) => match call.arguments.get(*place) {
            Some(ty) => *ty,
            None if call.has_spread => return None,
            None => return Some(missing(*place, call.arguments.len())),
        },
        Argument::Field(_) if call.has_spread => return None,
        Argument::Field(name) => match field(types, call.arguments.last().copied(), name) {
            Field::Of(ty) => ty,
            Field::Unknown => return None,
            Field::Missing => return Some(format!("the last argument has no field `{name}`")),
        },
    };
    let kind = placeholder.spec.kind.filter(|kind| NUMBER_KINDS.contains(*kind))?;
    let is_other = types.members(ty).into_iter().all(|member| is_no_number(types, member));
    is_other.then(|| format!("`{kind}` is for a number, and the argument is of type `{}`", types.display(ty)))
}

fn missing(place: usize, given: usize) -> String {
    match given {
        0 => format!("the template asks for the argument {place}, and the call gives none"),
        1 => format!("the template asks for the argument {place}, and the call gives one"),
        _ => format!("the template asks for the argument {place}, and the call gives {given}"),
    }
}

/// The calls of the modules of the program with a template that is known.
fn calls(program: &Program) -> Vec<Call> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    out: &'o mut Vec<Call>,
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
    fn call(&self, call: &CallExpr) -> Option<Call> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let place = self.place_of_template(self.names.named(callee)?)?;
        let template = call.args.get(place).filter(|_| call.args[..=place].iter().all(|arg| arg.spread.is_none()))?;
        let given = &call.args[place + 1..];
        let whole = given.iter().take_while(|arg| arg.spread.is_none());
        let arguments = whole.map(|arg| program.type_of(file, &arg.expr)).collect::<Option<Vec<_>>>()?;
        Some(Call {
            place: Misfit::at(Code::TextFormatArgs, file, template.expr.span()),
            template: templates::known_text(program, file, &template.expr)?,
            has_spread: arguments.len() < given.len(),
            arguments,
        })
    }

    /// The place of the template among the arguments of the function `symbol`, when it is one of `rt:text`.
    fn place_of_template(&self, symbol: SymbolId) -> Option<usize> {
        let program = self.names.program;
        let info = &program.symbols[symbol];
        templates::place(program, info.file, &info.name)
    }
}
