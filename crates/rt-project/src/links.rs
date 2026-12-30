//! The module `rt:ui/routes` of one program (067 FR-005): the patterns of its routes, the parameters of each one and the
//! texts that are an address of theirs. It takes the place of the file of the library, which has any address as right.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rtc_resolve::provider::{Entry, SourceProvider};
use rtc_resolve::routes::Route;
use rtc_resolve::rules::Context;

use crate::project::{Project, ProjectError};

/// The file of the library, in the folder of a toolchain.
const MODULE: &str = "std/ui/routes.ts";
/// Its text, and the end of the line of `BASE_PATH` in it.
const OF_LIBRARY: &str = include_str!("../../../std/ui/routes.ts");
const NO_BASE: &str = "BASE_PATH: string = \"\";\n";

/// What is in the module besides the routes, as in the file of the library.
const START: &str = "\
/** What a parameter of a route may be: its text is what goes in the address. */
export type RouteValue = string | number | i64;

interface NoParams {}

/** The parameters of each pattern. */
export interface RouteParams {
";

const PATTERNS: &str = "\
}

/** The patterns of the routes. */
export type RoutePattern = keyof RouteParams;

/** The parameters that the pattern `P` needs. Those of a `[...rest]` are a list, with a value for each segment. */
export type ParamsOf<P extends RoutePattern> = RouteParams[P];

/** The addresses of the routes. */
export type RoutePath =
";

/// A text of the program between double quotes.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The names of the parameters of `pattern`, and whether each one is a list.
fn parameters(pattern: &str) -> impl Iterator<Item = (&str, bool)> {
    pattern.split('/').filter_map(|segment| {
        let rest = segment.strip_prefix('*').map(|name| (name, true));
        rest.or_else(|| segment.strip_prefix(':').map(|name| (name, false)))
    })
}

/// The type of the parameters of `pattern`.
fn type_of_parameters(pattern: &str) -> String {
    let fields = parameters(pattern).map(|(name, is_list)| {
        let is_name = name.chars().all(|letter| letter.is_alphanumeric() || letter == '_');
        let name = if is_name { name.to_owned() } else { quoted(name) };
        format!(
            "readonly {name}: {}RouteValue{}",
            if is_list { "readonly " } else { "" },
            if is_list { "[]" } else { "" }
        )
    });
    let fields: Vec<String> = fields.collect();
    if fields.is_empty() { "NoParams".to_owned() } else { format!("{{ {} }}", fields.join("; ")) }
}

/// The type of the addresses of `pattern`.
fn type_of_address(pattern: &str) -> String {
    if parameters(pattern).next().is_none() {
        return quoted(pattern);
    }
    let segment = |segment: &str| {
        let is_parameter = segment.starts_with(['*', ':']);
        let text = || segment.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${");
        if is_parameter { "${string}".to_owned() } else { text() }
    };
    format!("`{}`", pattern.split('/').map(segment).collect::<Vec<_>>().join("/"))
}

/// The module for `routes`, which are under `base_path`; nothing when the file of the library says the same.
fn module(routes: &[Route], base_path: &str) -> Option<String> {
    // A pattern with a star among other signs is for the parts of a sitemap, which nobody links to.
    let is_linked = |pattern: &&str| !pattern.split('/').any(|segment| segment.rfind('*').is_some_and(|at| at > 0));
    let patterns: BTreeSet<&str> = routes.iter().map(|route| route.pattern.as_str()).filter(is_linked).collect();
    let base = quoted(base_path.trim_end_matches('/'));
    if patterns.is_empty() {
        return (!base_path.is_empty()).then(|| OF_LIBRARY.replace(NO_BASE, &format!("BASE_PATH: string = {base};\n")));
    }
    let mut out = START.to_owned();
    for pattern in &patterns {
        let _ = writeln!(out, "  readonly {}: {};", quoted(pattern), type_of_parameters(pattern));
    }
    out.push_str(PATTERNS);
    let addresses: Vec<String> = patterns.iter().map(|pattern| format!("  | {}", type_of_address(pattern))).collect();
    let _ = write!(
        out,
        "{};\n\n/** The `routing.base_path` of `rt.toml`, which is before every address that the browser sees. */\n\
         export const BASE_PATH: string = {base};\n\n\
         /** The module that follows the links in the browser. The compiler writes it for a program with a `Link`. */\n\
         export const ROUTER: string = \"\";\n",
        addresses.join("\n")
    );
    Some(out)
}

/// The module of `project`; nothing when it is that of the library.
///
/// # Errors
///
/// When the manifest of a dependency is wrong.
pub fn of(project: &Project, files: &(dyn SourceProvider + Sync)) -> Result<Option<String>, ProjectError> {
    let routes = project.entries(files, &project.context()?).routes;
    Ok(module(&routes, project.manifest.text("routing.base_path")))
}

/// The files of a check, where the module has the routes of the program.
pub(crate) struct WithRoutes<'a> {
    files: &'a (dyn SourceProvider + Sync),
    /// The path of the module and its text.
    module: Option<(String, String)>,
}

impl<'a> WithRoutes<'a> {
    pub(crate) fn new(
        files: &'a (dyn SourceProvider + Sync),
        context: &Context,
        routes: &[Route],
        base_path: &str,
    ) -> Self {
        let module = if context.is_std { None } else { module(routes, base_path) };
        Self { files, module: module.map(|text| (format!("{}/{MODULE}", context.toolchain), text)) }
    }
}

impl SourceProvider for WithRoutes<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let own = self.module.as_ref().filter(|(place, _)| place == path);
        own.map(|(_, text)| text.clone().into_bytes()).or_else(|| self.files.read(path))
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        self.files.entries(dir)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        self.files.real_path(path)
    }
}
