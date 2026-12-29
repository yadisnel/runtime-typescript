//! `textDocument/rename`: a name changed in every module of the project. The project is checked with the change before
//! the editor has it: one that gives an error, or that joins two names, is refused.

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Code, Diagnostic, Edit, Origin, Severity, Span};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::handlers::navigation::mentions;
use crate::handlers::{UriOf, routes, workspace_edit};
use crate::language::{Asked, Checked};
use crate::message::{ErrorCode, object};
use crate::names::{Form, Mention, Place};
use crate::overlay::range;
use crate::server::Refusal;

fn refused(why: impl Into<String>) -> Refusal {
    Refusal { code: ErrorCode::RequestFailed, message: why.into() }
}

/// What a request renames, and every mention of it.
///
/// # Errors
///
/// When there is no name under the cursor, or something outside the project declares it.
fn renamed(asked: Asked<'_>, params: &Value) -> Result<(Mention, Vec<Mention>), Refusal> {
    let found = mentions(asked, params)?;
    let nothing = || refused("there is no name to change here");
    let (Some(names), Some(mention)) = (asked.project.names(), found.first()) else { return Err(nothing()) };
    if mention.root.start == mention.root.end {
        return Err(nothing());
    }
    let all: Vec<Mention> = names.of_root(mention.root).copied().collect();
    let outside = |mention: &Mention| asked.project.sources[mention.place.source].origin != Origin::Project;
    if outside(&Mention { place: mention.root, ..*mention }) || all.iter().any(outside) {
        return Err(refused("the name is declared outside the project"));
    }
    Ok((*mention, all))
}

fn text(project: &Checked, place: Place) -> &str {
    project.sources[place.source].text.get(place.start as usize..place.end as usize).unwrap_or_default()
}

/// Whether a text is the name of a variable: a program that declares it parses.
fn is_name(name: &str) -> bool {
    let fits = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let program = format!("let {name} = 1;\n");
    !name.is_empty() && name.chars().all(fits) && parse_file(program.as_bytes(), FileKind::Ts).diagnostics.is_empty()
}

/// `textDocument/prepareRename`: the text that changes.
///
/// # Errors
///
/// When there is nothing to rename.
pub fn prepare(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let (mention, _) = renamed(asked, params)?;
    let index = LineIndex::new(&asked.project.sources[asked.source].text);
    let place = mention.place;
    let shown = text(asked.project, place);
    Ok(object([("range", range(&index, (place.start, place.end))), ("placeholder", shown.into())]))
}

/// The change of a mention.
fn edit(project: &Checked, mention: &Mention, name: &str) -> Edit {
    let Place { source, start, end } = mention.place;
    let old = text(project, mention.place);
    let text = match mention.form {
        Form::Plain => name.to_owned(),
        Form::ShorthandVariable => format!("{old}: {name}"),
        Form::ShorthandProperty => format!("{name}: {old}"),
    };
    Edit { span: Span { file: source, start, end }, text }
}

/// How many errors a project has. When a file is going to move, the parameters that its path does not have yet are none.
fn errors(project: &Checked, moves: bool) -> usize {
    let is_early = |d: &Diagnostic| moves && d.code == Code::RouteParameter.name();
    let is_wrong = |d: &&Diagnostic| d.severity == Severity::Error && !is_early(d);
    project.analysis.iter().flat_map(|a| &a.found).filter(is_wrong).count()
}

/// Where a byte is after the edits made before it in its file.
fn moved(edits: &[Edit], source: usize, start: u32) -> u32 {
    let before = edits.iter().filter(|edit| edit.span.file == source && edit.span.start < start);
    let (added, removed) = before.fold((0, 0), |(added, removed), edit| {
        (added + u32::try_from(edit.text.len()).unwrap_or(0), removed + edit.span.end - edit.span.start)
    });
    start + added - removed
}

/// `textDocument/rename`.
///
/// # Errors
///
/// When there is nothing to rename, the name is not one, or the program would change with it.
pub fn answer(asked: Asked<'_>, params: &Value, uri: UriOf<'_>) -> Result<Value, Refusal> {
    let project = asked.project;
    let name = params.get("newName").and_then(Value::as_str).ok_or_else(Refusal::parameters)?;
    let name = name.strip_prefix('#').unwrap_or(name);
    if !is_name(name) {
        return Err(refused(format!("`{name}` is not a name")));
    }
    let (mention, all) = renamed(asked, params)?;
    let route = routes::moves(project, mention.root, name);
    if let Some(route) = route.as_ref().filter(|route| route.is_taken(project)) {
        return Err(refused(format!("there is already a `{}`", route.to)));
    }
    let known = project.names();
    let others = route.iter().flat_map(|route| &route.roots).filter(|root| **root != mention.root);
    let others = others.flat_map(|root| known.into_iter().flat_map(|names| names.of_root(*root)));
    let edits: Vec<Edit> = all.iter().chain(others).map(|mention| edit(project, mention, name)).collect();
    let taken = || refused(format!("the program changes with the name `{name}`: another thing has it"));
    let after = project.with(&edits).ok_or_else(taken)?;
    let start = moved(&edits, mention.root.source, mention.root.start);
    let names = after.names().ok_or_else(taken)?;
    let source = after.source(&project.paths[mention.root.source]).ok_or_else(taken)?;
    let declared = names.at(source, start).into_iter().map(|mention| mention.root).find(|root| root.start == start);
    let count = declared.map_or(0, |root| names.of_root(root).count());
    if errors(&after, route.is_some()) > errors(project, route.is_some()) || count != all.len() {
        return Err(taken());
    }
    Ok(match route {
        Some(route) => route.written(project, edits, uri),
        None => workspace_edit(project, &edits, uri),
    })
}
