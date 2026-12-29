//! `comptime::capture` and `comptime::not-serializable` (015 FR-001, FR-002): the calls of `comptime` whose closure uses
//! what the build does not have, or whose result cannot be written in the executable.

use rtc_analysis::model::{Model, Node};
use rtc_comptime::check::{Problem, Refused, captures, result};
use rtc_comptime::find::find;
use rtc_diag::Code;
use rtc_types::Checked;
use rtc_types::intern::TypeId;

use crate::text_names::Misfit;

/// The calls that are wrong, in the order of the program. One with type errors is not asked.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    if !checked.diagnostics.is_empty() {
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
