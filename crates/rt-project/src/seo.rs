//! What `rt check --seo` finds: the pages of a site with the same canonical URL.

use std::collections::{BTreeMap, HashMap, HashSet};

use rt_lint::Canonical;
use rt_std_web::url::Url;
use rtc_diag::{Code, Diagnostic, Span};
use rtc_resolve::entries::EntryKind;
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::routes::Route;

use crate::analysis::{Analysis, SITE};
use crate::linted::of_project;
use crate::project::{Project, ProjectError};

const ROUTES: &str = "src/routes/";
const BASE: &str = "routing.base_path";
/// The folder of the assets, whose addresses have the base path already.
const ASSETS: &str = "/_a/";
/// The files of a folder whose metadata its pages have, from the outside in.
const AROUND: [&str; 2] = ["_layout.tsx", "_template.tsx"];
/// The site of a project that does not say its own. Nobody can have this name.
const NO_SITE: &str = "https://site.invalid";

/// A page with a canonical URL.
struct Page<'a> {
    /// Its route, with the host of one that has it.
    route: String,
    /// The URL as the program writes it.
    text: &'a str,
    /// Where the program writes it.
    span: Span,
}

/// A warning for each canonical URL that several pages have.
///
/// # Errors
///
/// When the manifest of a dependency is wrong.
pub fn findings(
    project: &Project,
    analysis: &Analysis,
    files: &(dyn SourceProvider + Sync),
) -> Result<Vec<Diagnostic>, ProjectError> {
    let routes = project.entries(files, &project.context()?).routes;
    let sources = of_project(analysis, &[]);
    let canonicals = rt_lint::canonicals(&analysis.checked.program, &sources);
    let said: HashMap<&str, &Canonical> =
        sources.iter().filter_map(|file| Some((file.path, canonicals.get(&file.source)?))).collect();
    let site = project.manifest.text(SITE);
    let site = if site.is_empty() { NO_SITE } else { site };
    let base = project.manifest.text(BASE).trim_end_matches('/');
    let mut pages: BTreeMap<String, Vec<Page<'_>>> = BTreeMap::new();
    let mut seen = HashSet::new();
    for route in routes.iter().filter(|route| route.kind == EntryKind::Page) {
        // An optional catch-all gives two routes to its file.
        if !seen.insert(&route.file) {
            continue;
        }
        let Some((text, span)) = of_page(&said, &route.file) else { continue };
        if let Some(url) = whole(&placed(text, base), route, site) {
            pages.entry(url).or_default().push(Page { route: shown(route), text, span });
        }
    }
    Ok(pages.into_values().filter(|pages| pages.len() > 1).map(|pages| finding(&pages)).collect())
}

/// The canonical URL of the page `file` once the metadata of its layouts are merged with its own; none without one, or with
/// one that the program does not say.
fn of_page<'a>(said: &HashMap<&str, &'a Canonical>, file: &str) -> Option<(&'a str, Span)> {
    let folders = file.match_indices('/').map(|(at, _)| &file[..=at]).filter(|folder| folder.starts_with(ROUTES));
    let around = folders.flat_map(|folder| AROUND.map(|name| format!("{folder}{name}")));
    let of_layouts = around.filter_map(|path| said.get(&*path).copied());
    let own = said.get(file).copied().unwrap_or(&Canonical::Unknown);
    match of_layouts.chain([own]).rfind(|one| **one != Canonical::Nothing)? {
        Canonical::Is(text, span) => Some((text, *span)),
        Canonical::Nothing | Canonical::Unknown => None,
    }
}

/// `text` as the browser sees it, under `base` when it is a path of the program.
fn placed(text: &str, base: &str) -> String {
    let is_path = text.starts_with('/') && !text[1..].starts_with(['/', '\\']);
    let is_placed = text.strip_prefix(base).is_some_and(|rest| rest.starts_with(ASSETS));
    if is_path && !is_placed { format!("{base}{text}") } else { text.to_owned() }
}

/// `text` as a whole URL, from the address of the host of its page or from that of the site.
fn whole(text: &str, route: &Route, site: &str) -> Option<String> {
    let site = route.host.as_ref().map_or_else(|| site.to_owned(), |host| format!("https://{host}"));
    Some(Url::parse(text, Url::parse(&site, None).as_ref())?.to_string())
}

fn shown(route: &Route) -> String {
    route.host.as_ref().map_or_else(|| route.pattern.clone(), |host| format!("//{host}{}", route.pattern))
}

/// The routes of `pages`, as in "`/a`, `/b` and `/c`".
fn listed<'p>(pages: impl IntoIterator<Item = &'p Page<'p>>) -> String {
    let mut routes: Vec<String> = pages.into_iter().map(|page| format!("`{}`", page.route)).collect();
    let last = routes.pop().unwrap_or_default();
    if routes.is_empty() { last } else { format!("{} and {last}", routes.join(", ")) }
}

/// The warning of the pages with one URL, at each place that gives it.
fn finding(pages: &[Page<'_>]) -> Diagnostic {
    let message = format!("the pages {} have the same canonical URL, `{}`", listed(pages), pages[0].text);
    let mut places: Vec<Span> = Vec::new();
    for page in pages {
        if !places.contains(&page.span) {
            places.push(page.span);
        }
    }
    let of = |span: Span| format!("that of {}", listed(pages.iter().filter(|page| page.span == span)));
    let first = Code::RouteSameCanonical.diagnostic(message).at(places[0], of(places[0]));
    places[1..].iter().fold(first, |found, span| found.label(*span, of(*span)))
}
