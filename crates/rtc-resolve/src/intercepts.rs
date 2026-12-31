//! The intercepting routes: the pages of a folder `(.)name`, `(..)name` or `(...)name` take the place of the page
//! of their address when the browser goes there from a page of the layout beside the folder.

use std::cmp::Reverse;

use crate::codes::ROUTE_INTERCEPT;
use crate::entries::{Diagnostic, EntryKind};
use crate::routes::{Route, above, folder_pattern, is_above_the_root, is_same, starts_like};
use crate::slots::slot_of;

const LAYOUT: &str = "_layout.tsx";
const ROUTES: &str = "src/routes/";

/// An intercepting page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intercept {
    /// The page, with the address that it is shown for.
    pub page: Route,
    /// The folder of the layout that shows it, with a `/` at the end.
    pub parent: String,
    /// The slot of that layout that shows it; none for the content of the layout.
    pub slot: Option<String>,
}

/// The folder that the marked part of the path `path` is in, with a `/` at the end, when `path` is an intercepting file. The
/// files of a slot inside such a folder are of the slot.
fn folder_of(path: &str) -> Option<&str> {
    let mut at = ROUTES.len();
    let mut found = None;
    for part in path.strip_prefix(ROUTES)?.split('/') {
        if part.starts_with('@') {
            found = None;
        } else if above(part).is_some() {
            found = Some(&path[..at]);
        }
        at += part.len() + 1;
    }
    found
}

/// What is wrong with the marks in the path of a file under `src/routes/`, by itself.
fn problem_of(path: &str, kind: EntryKind) -> Option<String> {
    let own = path.strip_prefix(ROUTES)?;
    let marked: Vec<&str> = own.split('/').filter(|part| above(part).is_some()).collect();
    let first = marked.first()?;
    if marked.len() > 1 {
        return Some(format!("`{}` is inside `{first}`, which intercepts already", marked[1]));
    }
    if is_above_the_root(own) {
        return Some(format!("`{first}` goes above `src/routes`"));
    }
    let is_wrong = matches!(kind, EntryKind::Endpoint | EntryKind::SiteFile | EntryKind::SocialImage);
    is_wrong.then(|| "an intercepting route has only pages, which are `.tsx` files".to_owned())
}

/// Adds the pages of the file `path` to `found` when it is an intercepting one. Gives whether it is.
pub(crate) fn take(
    path: &str,
    pages: impl Iterator<Item = Route>,
    kind: EntryKind,
    (found, diagnostics): (&mut Vec<Intercept>, &mut Vec<Diagnostic>),
) -> bool {
    if let Some(message) = problem_of(path, kind) {
        diagnostics.push(Diagnostic { code: ROUTE_INTERCEPT, message, file: path.to_owned() });
        return true;
    }
    let Some(folder) = folder_of(path) else { return false };
    let (parent, slot) = slot_of(folder).map_or((folder, None), |(parent, name)| (parent, Some(name.to_owned())));
    found.extend(pages.map(|page| Intercept { page, parent: parent.to_owned(), slot: slot.clone() }));
    true
}

/// Leaves in `found` the pages that can be shown, those of the innermost layouts first, and reports the others. `layouts` has the
/// files of the layouts.
pub(crate) fn check(
    found: &mut Vec<Intercept>,
    routes: &[Route],
    layouts: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) {
    found.sort_by_key(|one| (Reverse(one.parent.matches('/').count()), one.parent.clone(), one.page.file.clone()));
    let mut kept: Vec<Intercept> = Vec::with_capacity(found.len());
    for one in found.drain(..) {
        if let Some(message) = problem(&one, &kept, routes, layouts) {
            diagnostics.push(Diagnostic { code: ROUTE_INTERCEPT, message, file: one.page.file.clone() });
        } else {
            kept.push(one);
        }
    }
    *found = kept;
}

/// Why nothing would show the page `one`.
fn problem(one: &Intercept, others: &[Intercept], routes: &[Route], layouts: &[String]) -> Option<String> {
    let Intercept { page, parent, slot } = one;
    let is_target = |route: &Route| route.host == page.host && is_same(&route.pattern, &page.pattern);
    if !routes.iter().any(|route| route.kind == EntryKind::Page && is_target(route)) {
        return Some(format!("no page has the address `{}`, which a full load shows", page.pattern));
    }
    if slot_of(parent).is_some() {
        return Some("the layout is inside a slot, whose parts the browser does not know".to_owned());
    }
    if !layouts.contains(&format!("{parent}{LAYOUT}")) {
        let what = slot.as_ref().map_or_else(|| "the page".to_owned(), |name| format!("the slot `@{name}`"));
        return Some(format!("no layout shows {what}: there is no `{parent}{LAYOUT}`"));
    }
    let own = folder_pattern(parent.strip_prefix(ROUTES).unwrap_or_default());
    if !starts_like(&page.pattern, &own) {
        let address = &page.pattern;
        return Some(format!("`{address}` does not begin with the parameters of `{own}`, which the layout needs"));
    }
    let same = others.iter().find(|other| other.parent == *parent && is_target(&other.page))?;
    Some(format!("`{}` intercepts `{}` in the same layout", same.page.file, page.pattern))
}
