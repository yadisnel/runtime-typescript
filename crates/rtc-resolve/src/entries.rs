//! The entry points of a project: `src/main.ts`, the files under `src/routes/`, the middleware,
//! `src/config.ts`, the `*.server.ts` files of server functions, the tests and the exports of a package.

use std::path::Path;

use rtc_syntax::ext::{ModuleKind, classify as classify_file};
use rtc_syntax::parse::FileKind;

use crate::codes::{NOT_FOUND, ROUTE_HOST, ROUTE_RESERVED, ROUTE_SLOT};
use crate::covers::is_cover;
use crate::given;
use crate::intercepts::{self, Intercept};
use crate::provider::SourceProvider;
use crate::routes::{Route, folder_pattern, host, order, patterns, problem_of_host, reserved};
use crate::slots::{Slot, is_default, slot_of, slots};

/// What an entry point is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryKind {
    /// `src/main.ts`.
    Main,
    /// A `.tsx` file under `src/routes/`.
    Page,
    /// A `.ts` file under `src/routes/`.
    Endpoint,
    /// `sitemap.ts`, `robots.ts` or `manifest.ts` in `src/routes/`.
    SiteFile,
    /// An `opengraph-image.tsx` under `src/routes/`.
    SocialImage,
    /// An icon of the site in `src/routes/`: `icon.png`, `icon.svg`, `apple-icon.png` or `favicon.ico`.
    Icon,
    /// `src/middleware.ts` or a `middleware.ts` under `src/routes/`.
    Middleware,
    /// `_layout.tsx`, `_error.tsx` or another file under `src/routes/` that goes around the pages.
    Layout,
    /// `src/config.ts`.
    Config,
    /// A file under `tests/`, or a `*.test.ts` or `*.test.tsx` under `src/`.
    Test,
    /// A `*.server.ts` file under `src/`.
    ServerFunctions,
    /// The file that `rt run` compiles.
    Script,
    /// A file of `package.exports`, or `src/mod.ts` of a package that declares none.
    Export,
}

/// An entry point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its path from the project's folder.
    pub path: String,
    /// What it is.
    pub kind: EntryKind,
    /// Its route patterns, or the pattern of the folder a middleware or layout covers.
    pub patterns: Vec<String>,
}

/// A problem with the entry points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Its code.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The file it points at, from the project's folder.
    pub file: String,
}

/// The entry points of a project, its routes in order and the problems found.
#[derive(Clone, Debug, Default)]
pub struct Entries {
    /// Every entry point.
    pub entries: Vec<Entry>,
    /// The routes, ordered as `contracts/routes.md` says.
    pub routes: Vec<Route>,
    /// The slots of the layouts.
    pub slots: Vec<Slot>,
    /// The intercepting pages, those of the innermost layouts first.
    pub intercepts: Vec<Intercept>,
    /// Problems, such as `route::duplicate`.
    pub diagnostics: Vec<Diagnostic>,
}

/// The folder of the routes.
const ROUTES: &str = "src/routes/";

/// The names of the files that a robot or a browser asks a site for, and the patterns of each one. The star is for the
/// number of a part of the sitemap.
const SITE_FILES: [(&str, &[&str]); 3] = [
    ("sitemap", &["/sitemap.xml", "/sitemap-*.xml"]),
    ("robots", &["/robots.txt"]),
    ("manifest", &["/manifest.webmanifest"]),
];

/// The names of the icons of a site, which are for the root of a host.
const ICONS: [&str; 4] = ["apple-icon.png", "favicon.ico", "icon.png", "icon.svg"];
/// The file that draws the social image of a folder, and the name that the image has in its URL.
const SOCIAL_IMAGE: (&str, &str) = ("opengraph-image.tsx", "opengraph-image.png");

/// Whether the file at `path` draws a social image.
pub(crate) fn is_social_image(path: &str) -> bool {
    path.starts_with(ROUTES) && path.rsplit('/').next() == Some(SOCIAL_IMAGE.0)
}

fn is_icon(path: &str) -> bool {
    let Some(own) = path.strip_prefix(ROUTES) else { return false };
    let (folder, name) = own.rsplit_once('/').unwrap_or(("", own));
    ICONS.contains(&name) && folder_pattern(folder) == "/"
}

/// The name and the patterns of the file at `path` when it is one of those, which are for the root of a host.
pub(crate) fn site_file(path: &str) -> Option<(&'static str, &'static [&'static str])> {
    let stem = path.strip_prefix(ROUTES)?.strip_suffix(".ts")?;
    let (folder, name) = stem.rsplit_once('/').unwrap_or(("", stem));
    let found = SITE_FILES.into_iter().find(|(own, _)| *own == name)?;
    (folder_pattern(folder) == "/").then_some(found)
}

/// What the name of the module of a text of Markdown or MDX has after that of the text.
const MADE: &str = ".tsx";
/// The components that write the elements of the texts of a folder, which are no page.
const COMPONENTS: &str = "mdx-components.tsx";

/// Whether the file at `path` is a text of Markdown or MDX.
fn is_text(path: &str) -> bool {
    matches!(extension(path), Some("md" | "mdx"))
}

pub(crate) fn extension(path: &str) -> Option<&str> {
    Path::new(path).extension()?.to_str()
}

/// The text of Markdown or MDX that the module at `path` is made from; none when it is made from none.
#[must_use]
pub fn text_of(path: &str) -> Option<&str> {
    path.strip_suffix(MADE).filter(|text| is_text(text))
}

/// Whether the module of `entry` has the handler that the library makes for its address, which is of the runtime.
fn is_given(entry: &Entry, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> bool {
    let [pattern] = entry.patterns.as_slice() else { return false };
    let maker = given::maker(pattern).filter(|_| entry.kind == EntryKind::Endpoint);
    maker.is_some_and(|maker| read(&entry.path).is_some_and(|source| given::is_given(&source, maker)))
}

/// Adds the routes of `entry` to those of `found`, or to `slotted` when it is of a slot. An intercepting page has its own list.
/// `is_given` is what [`is_given`] says of it.
fn add_routes(entry: &Entry, is_given: bool, found: &mut Entries, slotted: &mut Vec<Route>) {
    let Entry { path, kind, patterns } = entry;
    let (EntryKind::Page | EntryKind::Endpoint | EntryKind::SiteFile | EntryKind::SocialImage) = *kind else { return };
    let host = host(path.strip_prefix(ROUTES).unwrap_or_default()).map(str::to_owned);
    let route =
        |pattern: &String| Route { pattern: pattern.clone(), host: host.clone(), file: path.clone(), kind: *kind };
    if let Some(prefix) = patterns.iter().find_map(|pattern| reserved(pattern)).filter(|_| !is_given) {
        let maker = patterns.iter().find_map(|pattern| given::maker(pattern));
        let message = maker.map_or_else(
            || format!("the addresses under `{prefix}` are of the runtime; rename the folder"),
            |maker| format!("each method of this address of the runtime is a `{maker}(…)` of `rt:storage`"),
        );
        found.diagnostics.push(Diagnostic { code: ROUTE_RESERVED, message, file: path.clone() });
    }
    let pages = patterns.iter().map(route).filter(|_| !is_default(path));
    if intercepts::take(path, pages, *kind, (&mut found.intercepts, &mut found.diagnostics)) {
        return;
    }
    let is_of_slot = slot_of(path).is_some();
    let is_page = *kind == EntryKind::Page;
    if is_of_slot && !is_page {
        let message = "a slot has only pages, which are `.tsx` files".to_owned();
        found.diagnostics.push(Diagnostic { code: ROUTE_SLOT, message, file: path.clone() });
    }
    let to = if is_of_slot { slotted } else { &mut found.routes };
    if !is_default(path) && (is_page || !is_of_slot) {
        to.extend(patterns.iter().map(route));
    }
}

/// The entry points of the project in `project`.
#[must_use]
pub fn entries(provider: &dyn SourceProvider, project: &str) -> Entries {
    let mut found = Entries::default();
    let mut slotted: Vec<Route> = Vec::new();
    for path in files(provider, project, "src") {
        let path = if path.starts_with(ROUTES) && is_text(&path) { path + MADE } else { path };
        if let Some(entry) = classify(&path) {
            let own = path.strip_prefix(ROUTES).unwrap_or_default();
            if let Some(message) = problem_of_host(own) {
                found.diagnostics.push(Diagnostic { code: ROUTE_HOST, message, file: path.clone() });
            }
            let read = |path: &str| provider.read(&format!("{project}/{path}"));
            add_routes(&entry, is_given(&entry, &read), &mut found, &mut slotted);
            found.entries.push(entry);
        }
    }
    for path in files(provider, project, "tests") {
        if is_source(&path) {
            found.entries.push(Entry { path, kind: EntryKind::Test, patterns: Vec::new() });
        }
    }
    let paths = |is_wanted: &dyn Fn(&Entry) -> bool| -> Vec<String> {
        found.entries.iter().filter(|entry| is_wanted(entry)).map(|entry| entry.path.clone()).collect()
    };
    let defaults = paths(&|entry| entry.kind == EntryKind::Page && is_default(&entry.path));
    let layouts = paths(&|entry| entry.kind == EntryKind::Layout);
    let files = (defaults.as_slice(), layouts.as_slice());
    found.slots = slots(slotted, &found.intercepts, files, &mut found.routes, &mut found.diagnostics);
    order(&mut found.routes, &mut found.diagnostics);
    intercepts::check(&mut found.intercepts, &found.routes, &layouts, &mut found.diagnostics);
    found
}

impl Entries {
    /// Reports the folders of hosts that are not among `hosts`, the ones of the project.
    pub fn check_hosts(&mut self, hosts: &[&str]) {
        let known = |route: &Route| route.host.as_deref().is_none_or(|host| hosts.contains(&host));
        for route in self.routes.iter().filter(|route| !known(route)) {
            let host = route.host.as_deref().unwrap_or_default();
            let message = format!("`{host}` is not in `routing.hosts` of `rt.toml`");
            self.diagnostics.push(Diagnostic { code: ROUTE_HOST, message, file: route.file.clone() });
        }
    }

    /// Adds the files a package exports, `exports` of its manifest: `src/mod.ts`, if it is there, when it has none.
    /// One that is an entry point already stays as it is.
    pub fn add_exports(&mut self, provider: &dyn SourceProvider, project: &str, exports: &[String]) {
        let default = || files(provider, project, "src").into_iter().filter(|path| path == DEFAULT_EXPORT).collect();
        let exported: Vec<String> = if exports.is_empty() { default() } else { exports.to_vec() };
        for path in exported {
            let path = path.strip_prefix("./").unwrap_or(&path).to_owned();
            if self.entries.iter().any(|entry| entry.path == path) {
                continue;
            }
            if provider.read(&format!("{project}/{path}")).is_none() {
                let message = format!("`package.exports` names `{path}`, which does not exist");
                self.diagnostics.push(Diagnostic { code: NOT_FOUND, message, file: path.clone() });
            }
            self.entries.push(Entry { path, kind: EntryKind::Export, patterns: Vec::new() });
        }
    }
}

/// The file a package without `exports` exports.
const DEFAULT_EXPORT: &str = "src/mod.ts";

/// Whether a path is TypeScript source that can run, not a declaration file.
fn is_source(path: &str) -> bool {
    matches!(classify_file(path), ModuleKind::Source(FileKind::Ts | FileKind::Tsx))
}

/// The entry a file under `src/` is, if any.
fn classify(path: &str) -> Option<Entry> {
    if is_icon(path) {
        return Some(Entry { path: path.to_owned(), kind: EntryKind::Icon, patterns: Vec::new() });
    }
    if !is_source(path) {
        return None;
    }
    let entry = |kind, patterns| Some(Entry { path: path.to_owned(), kind, patterns });
    let name = path.rsplit('/').next().unwrap_or(path);
    if name.ends_with(".test.ts") || name.ends_with(".test.tsx") {
        return entry(EntryKind::Test, Vec::new());
    }
    if name.ends_with(".server.ts") {
        return entry(EntryKind::ServerFunctions, Vec::new());
    }
    match path {
        "src/main.ts" => return entry(EntryKind::Main, Vec::new()),
        "src/config.ts" => return entry(EntryKind::Config, Vec::new()),
        "src/middleware.ts" => return entry(EntryKind::Middleware, vec!["/".to_owned()]),
        _ => {}
    }
    let under = path.strip_prefix("src/routes/")?;
    if let Some((_, patterns)) = site_file(path) {
        return entry(EntryKind::SiteFile, patterns.iter().map(|pattern| (*pattern).to_owned()).collect());
    }
    let folder = under.rsplit_once('/').map_or("", |(folder, _)| folder);
    match name {
        "middleware.ts" => entry(EntryKind::Middleware, vec![folder_pattern(folder)]),
        COMPONENTS => None,
        _ if name == SOCIAL_IMAGE.0 => {
            let folder = &under[..under.len() - name.len()];
            entry(EntryKind::SocialImage, patterns(&format!("{folder}{}", SOCIAL_IMAGE.1)))
        }
        _ if is_cover(name) => entry(EntryKind::Layout, vec![folder_pattern(folder)]),
        _ if classify_file(name) == ModuleKind::Source(FileKind::Tsx) => {
            let stem = text_of(under).and_then(|text| Some(text.rsplit_once('.')?.0));
            entry(EntryKind::Page, patterns(stem.unwrap_or(&under[..under.len() - 4])))
        }
        _ => entry(EntryKind::Endpoint, patterns(&under[..under.len() - 3])),
    }
}

/// Every file under `project/<folder>`, as paths from the project's folder, in name order. A folder reached again
/// through a symbolic link is walked once.
fn files(provider: &dyn SourceProvider, project: &str, folder: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(dir) = pending.pop() {
        if !seen.insert(provider.real_path(&format!("{project}/{dir}"))) {
            continue;
        }
        let mut list = provider.entries(&format!("{project}/{dir}")).unwrap_or_default();
        list.sort_by(|a, b| b.name.cmp(&a.name));
        for entry in list {
            let path = format!("{dir}/{}", entry.name);
            if entry.dir { pending.push(path) } else { out.push(path) }
        }
    }
    out.sort();
    out
}
