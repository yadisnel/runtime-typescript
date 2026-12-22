//! `textDocument/codeAction`: the rewrites of the diagnostics of a place, and the order of the imports (FR-004).

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Code, Diagnostic, Edit};

use crate::handlers::diagnostics::diagnostic;
use crate::handlers::{imports, workspace_edit};
use crate::language::Asked;
use crate::message::object;
use crate::overlay::bytes;
use crate::server::Refusal;

const QUICK_FIX: &str = "quickfix";
const ORGANIZE_IMPORTS: &str = "source.organizeImports";

/// The kinds of the actions.
pub const KINDS: [&str; 2] = [QUICK_FIX, ORGANIZE_IMPORTS];

/// Whether the editor asks for a kind: with no list, for all but those that change a whole file.
fn wants(params: &Value, kind: &str) -> bool {
    let only = params.get("context").and_then(|context| context.get("only")).and_then(Value::as_array);
    let Some(only) = only.filter(|only| !only.is_empty()) else { return kind == QUICK_FIX };
    let holds = |asked: &str| kind.strip_prefix(asked).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    only.iter().filter_map(Value::as_str).any(holds)
}

/// What the action of a diagnostic does, for its menu.
fn title(d: &Diagnostic) -> String {
    let summary = || Code::from_name(d.code).map_or(d.message.as_str(), |code| code.summary());
    let what = d.help.as_deref().unwrap_or_else(summary);
    format!("Fix `{}`: {what}", d.code)
}

/// The actions of a range.
///
/// # Errors
///
/// When the parameters have no range.
pub fn answer(asked: Asked<'_>, params: &Value, uri: &dyn Fn(&str) -> String) -> Result<Value, Refusal> {
    let Asked { project, source } = asked;
    let indexes: Vec<LineIndex<'_>> = project.sources.iter().map(|source| LineIndex::new(&source.text)).collect();
    let range = params.get("range").and_then(|range| bytes(&indexes[source], range));
    let (start, end) = range.ok_or_else(Refusal::parameters)?;
    let mut actions = Vec::new();
    if wants(params, QUICK_FIX) {
        let meets = |d: &&Diagnostic| d.primary.as_ref().is_some_and(|p| p.span.start <= end && start <= p.span.end);
        for d in project.found(source).filter(|d| !d.edits.is_empty()).filter(meets) {
            actions.push(object([
                ("title", title(d).into()),
                ("kind", QUICK_FIX.into()),
                ("diagnostics", Value::Array(vec![diagnostic(project, &indexes, d, uri)])),
                ("isPreferred", true.into()),
                ("edit", workspace_edit(project, &d.edits, uri)),
            ]));
        }
    }
    if wants(params, ORGANIZE_IMPORTS) {
        let unused: Vec<Edit> = project
            .found(source)
            .filter(|d| d.code == Code::LintUnusedImport.name())
            .flat_map(|d| d.edits.iter().cloned())
            .collect();
        if let Some(edit) = imports::organized(&project.sources[source], source, &unused) {
            actions.push(object([
                ("title", "Organize the imports".into()),
                ("kind", ORGANIZE_IMPORTS.into()),
                ("edit", workspace_edit(project, &[edit], uri)),
            ]));
        }
    }
    Ok(Value::Array(actions))
}
