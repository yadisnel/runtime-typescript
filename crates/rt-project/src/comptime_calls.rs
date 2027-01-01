//! `comptime::capture` and `comptime::not-serializable`: the calls of `comptime` whose closure uses
//! what the build does not have, or whose result cannot be written in the executable.

use rtc_analysis::model::{Model, Node};
use rtc_comptime::check::{Problem, Refused, captures, result};
use rtc_comptime::find::find;
use rtc_diag::Code;
use rtc_swc::ast::Expr;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::TypeId;
use rtc_types::ir::Program;

use crate::text_names::Misfit;

/// The text of each file of a program; none for one that the checker adds.
pub(crate) type TextOf<'a> = &'a dyn Fn(usize) -> Option<&'a str>;

/// The global that a closure is given to.
const COMPTIME: &str = "comptime";
/// What a name written with an escape has.
const ESCAPE: &str = "\\u";

/// Whether the code that is walked names the global.
struct Names(bool);

impl<'a> Visit<'a> for Names {
    fn expr(&mut self, expr: &'a Expr) {
        self.0 |= matches!(expr, Expr::Ident(name) if name.sym == *COMPTIME);
        walk_expr(self, expr);
    }
}

/// Whether the code of `program`, whose files have the texts of `text_of`, names the global. The comments of the library
/// name it too. The module of the application, which the checker adds, has a call of its own that is right.
pub(crate) fn is_named(program: &Program, text_of: TextOf<'_>) -> bool {
    program.modules.iter().any(|module| {
        let may_name = |text: &str| text.contains(COMPTIME) || text.contains(ESCAPE);
        let mut names = Names(false);
        if text_of(module.file).is_some_and(may_name) {
            walk_module(&mut names, &module.ast);
        }
        names.0
    })
}

/// The calls that are wrong, in the order of the program, whose files have the texts of `text_of`. One with type errors is
/// not asked.
pub(crate) fn misfits(checked: &mut Checked, text_of: TextOf<'_>) -> Vec<Misfit> {
    // The model costs a walk over the whole program, and most programs have no call.
    if !checked.diagnostics.is_empty() || !is_named(&checked.program, text_of) {
        return Vec::new();
    }
    let model = Model::new(&checked.program);
    let sites = find(&model);
    let mut problems: Vec<Problem> = sites.iter().flat_map(|site| captures(&model, site, &sites)).collect();
    let results: Vec<(Node, TypeId)> = sites.iter().filter_map(|site| Some((site.node, site.result?))).collect();
    problems.extend(results.into_iter().filter_map(|(node, ty)| result(&mut checked.program, node, ty)));
    problems.into_iter().map(misfit).collect()
}

fn misfit(problem: Problem) -> Misfit {
    let (code, message) = match problem.refused {
        Refused::Capture { name: Some(name) } => {
            (Code::ComptimeCapture, format!("the build does not know the value of `{name}`"))
        }
        Refused::Capture { name: None } => {
            (Code::ComptimeCapture, "the build does not know which function this call is given".to_owned())
        }
        Refused::NotSerializable { path, ty } if path.is_empty() => {
            (Code::ComptimeNotSerializable, format!("a value of type `{ty}` cannot be written in the executable"))
        }
        Refused::NotSerializable { path, ty } => (
            Code::ComptimeNotSerializable,
            format!("`{path}` of the result has the type `{ty}`, which cannot be written in the executable"),
        ),
    };
    Misfit { message, ..Misfit::at(code, problem.node.file, problem.node.span()) }
}
