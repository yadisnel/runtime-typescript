//! The members of a workspace that a command takes (059 FR-017), and what it finds in all of them as one report.

use std::collections::HashSet;
use std::path::PathBuf;

use rt_names::MANIFEST_FILE;
use rt_pkg::manifest::Local;
use rt_pkg::workspace::Workspace;
use rt_project::project::{Project, ProjectError};
use rtc_diag::explain::nearest;
use rtc_diag::{Diagnostic, Label, Origin, Report, Severity, Source, Span};
use rtc_resolve::codes::PACKAGE_CYCLE;

use crate::args::Invocation;
use crate::cmd::check::paths;
use crate::cmd::project;
use crate::cmd::session::ready;

/// A project that a command works on.
pub(super) struct Member {
    pub project: Project,
    /// The files and folders of the command line that are of it; none for all.
    pub paths: Vec<PathBuf>,
    /// Its path from the root of the workspace, when the command chose among the members.
    pub path: Option<String>,
}

/// The projects of a command, with their packages on this machine: the one of its folder, the one of `-p`, those that
/// the work since the commit of `--affected` changes, or, with `--workspace` or at a root without a package, those of
/// the workspace.
pub(super) fn members(invocation: &Invocation) -> Result<Vec<Member>, ProjectError> {
    chosen(invocation, ready(invocation, project(invocation)?)?)
}

/// The projects of a command that is in `project`, without looking at their packages.
pub(super) fn chosen(invocation: &Invocation, project: Project) -> Result<Vec<Member>, ProjectError> {
    let paths = paths(invocation);
    let (named, since) = (invocation.value("-p"), invocation.value("--affected"));
    let all = invocation.has("--workspace");
    if named.is_none() && since.is_none() && !all && project.manifest.packages.package.is_some() {
        return Ok(vec![Member { project, paths, path: None }]);
    }
    let Some(workspace) = project.place()?.workspace else {
        let message = "`-p`, `--workspace` and `--affected` are for a workspace, and this project is not in one";
        return Err(ProjectError::Missing(message.to_owned()));
    };
    let taken = match (named, since) {
        (Some(name), _) => vec![called(&workspace, name)?],
        (None, Some(commit)) => workspace.affected_since(commit)?,
        (None, None) if all => workspace.members.iter().collect(),
        (None, None) => workspace.usual(),
    };
    if taken.is_empty() && since.is_none() {
        return Err(ProjectError::Missing("no folder of `[workspace] members` has a package".to_owned()));
    }
    let member = |local: &&Local| {
        let project = Project::find(&local.folder, Some(MANIFEST_FILE))?;
        Ok(Member { project, paths: Vec::new(), path: Some(workspace.path(local)) })
    };
    shared(taken.iter().map(member).collect::<Result<_, ProjectError>>()?, &paths)
}

/// The member with a name or a path.
fn called<'w>(workspace: &'w Workspace, name: &str) -> Result<&'w Local, ProjectError> {
    let by_path = || workspace.members.iter().find(|member| workspace.path(member) == name.trim_end_matches('/'));
    workspace.member(name).or_else(by_path).ok_or_else(|| {
        let near = nearest(name, workspace.members.iter().map(Local::name));
        let hint = near.map(|near| format!("; did you mean `{near}`?")).unwrap_or_default();
        ProjectError::Missing(format!("the workspace has no member `{name}`{hint}"))
    })
}

/// Gives each path of the command line to the member that has it; the members without any are left out.
fn shared(mut members: Vec<Member>, paths: &[PathBuf]) -> Result<Vec<Member>, ProjectError> {
    if paths.is_empty() {
        return Ok(members);
    }
    for path in paths {
        let missing = |why: String| ProjectError::Missing(format!("cannot read `{}`: {why}", path.display()));
        let real = path.canonicalize().map_err(|error| missing(error.to_string()))?;
        // The deepest folder is the one of the file: the root of a workspace may be a member too.
        let holders = members.iter_mut().filter(|member| real.starts_with(&member.project.folder));
        match holders.max_by_key(|member| member.project.folder.components().count()) {
            Some(member) => member.paths.push(real),
            None => return Err(missing("it is in no member of the workspace".to_owned())),
        }
    }
    members.retain(|member| !member.paths.is_empty());
    Ok(members)
}

/// What a command finds in several projects.
#[derive(Default)]
pub(super) struct Merged {
    pub found: Vec<Diagnostic>,
    pub sources: Vec<Source>,
    /// The packages of the workspace that are checked on their own.
    own: HashSet<String>,
    /// What is told once although several projects reach it.
    told: HashSet<(&'static str, String, Option<String>)>,
}

impl Merged {
    /// An empty report of these projects.
    pub fn of(members: &[Member]) -> Self {
        let several = members.iter().filter(|member| member.path.is_some());
        let own = several.map(|member| member.project.local().name().to_owned()).collect();
        Self { own, ..Self::default() }
    }

    /// Adds what was found in a project, whose files are then named from the root of the workspace.
    pub fn add(&mut self, member: &Member, found: Vec<Diagnostic>, sources: Vec<Source>) {
        let first = self.sources.len();
        for one in found {
            let source = one.primary.as_ref().and_then(|primary| sources.get(primary.span.file));
            if member.path.is_none() || self.is_new(&one, source) {
                self.found.push(moved(one, first));
            }
        }
        let folder = member.path.as_deref().filter(|path| *path != ".");
        self.sources.extend(sources.into_iter().map(|source| match (folder, &source.origin) {
            (Some(folder), Origin::Project) => Source { path: format!("{folder}/{}", source.path), ..source },
            _ => source,
        }));
    }

    /// Whether nothing has told a problem yet, nor will the member that it is of.
    fn is_new(&mut self, one: &Diagnostic, source: Option<&Source>) -> bool {
        let name = match source.map(|source| &source.origin) {
            Some(Origin::Dependency(name)) => name,
            _ if one.code != PACKAGE_CYCLE => return true,
            _ => "",
        };
        if one.code == PACKAGE_CYCLE {
            return self.told.insert((one.code, one.message.clone(), None));
        }
        !self.own.contains(name)
            && self.told.insert((one.code, one.message.clone(), source.map(|source| source.path.clone())))
    }

    /// The report, without the warnings when nobody asks for them.
    pub fn report(&mut self, is_quiet: bool) -> Report {
        let mut found = std::mem::take(&mut self.found);
        found.retain(|d| !is_quiet || d.severity == Severity::Error);
        Report::new(found)
    }
}

/// A diagnostic whose files start at another place of the list.
fn moved(one: Diagnostic, first: usize) -> Diagnostic {
    let span = |span: Span| Span { file: span.file + first, ..span };
    let label = |label: Label| Label { span: span(label.span), ..label };
    Diagnostic {
        primary: one.primary.map(label),
        secondary: one.secondary.into_iter().map(label).collect(),
        edits: one.edits.into_iter().map(|edit| rtc_diag::Edit { span: span(edit.span), ..edit }).collect(),
        ..one
    }
}
