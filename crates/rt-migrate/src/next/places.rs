//! From the files of a project of Next.js to those of the new one.

use crate::react::places::{Place, Role, params};

const SOURCE: &str = "src/";
const APP: &str = "app/";
const ROUTES: &str = "src/routes";

const SLOT: &str =
    "the name of a slot is the one of a prop in rt, with letters and digits: change it in the layout too";
const INTERCEPTED: &str = "rt has no intercepted routes";
const ERROR: &str = "write an `_error.tsx`, which gets the error and `ctx`";

/// Where the file at `path` goes. `is_server` says that all its functions are actions of the server.
pub fn placed(path: &str, is_server: bool) -> Place {
    let own = path.strip_prefix(SOURCE).unwrap_or(path);
    let own = own.strip_suffix(".mts").map_or_else(|| own.to_owned(), |stem| format!("{stem}.ts"));
    let other = |own: &str| {
        let path = format!("{SOURCE}{own}");
        Place { path: if is_server { served(&path) } else { path }, role: Role::Other, params: None, left: None }
    };
    if own == "middleware.ts" {
        return Place { role: Role::Middleware, ..other(&own) };
    }
    let Some(inside) = own.strip_prefix(APP) else { return other(&own) };
    let (folder, name) = inside.rsplit_once('/').unwrap_or(("", inside));
    let (role, end, left) = match name {
        "page.tsx" => (Role::Page, "index.tsx", None),
        "route.ts" => (Role::Route, "index.ts", None),
        "layout.tsx" => (Role::Layout, "_layout.tsx", None),
        "error.tsx" | "global-error.tsx" => (Role::Other, "", Some(ERROR)),
        "template.tsx" => (Role::Layout, "_template.tsx", None),
        "loading.tsx" => (Role::Page, "_loading.tsx", None),
        "not-found.tsx" => (Role::Page, "_not-found.tsx", None),
        "forbidden.tsx" => (Role::Page, "_forbidden.tsx", None),
        "unauthorized.tsx" => (Role::Page, "_unauthorized.tsx", None),
        "default.tsx" => (Role::Page, "_default.tsx", None),
        _ => return other(&own),
    };
    let segments: Vec<&str> = folder.split('/').filter(|segment| !segment.is_empty()).collect();
    let left = left.or_else(|| segments.iter().find_map(|segment| refused(segment)));
    if left.is_some() {
        return Place { left, ..other(&own) };
    }
    // What a page shows while it waits, and those of the errors, get no parameters.
    let has_params = role != Role::Page || end == "index.tsx";
    Place { path: file(&segments, end), role, params: params(&segments).filter(|_| has_params), left }
}

/// A file of actions.
fn served(path: &str) -> String {
    let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
    format!("{}.server.ts", stem.strip_suffix("/index").unwrap_or(stem))
}

fn refused(segment: &str) -> Option<&'static str> {
    if let Some(name) = segment.strip_prefix('@') {
        name.contains(|c: char| !c.is_ascii_alphanumeric() && c != '_').then_some(SLOT)
    } else {
        ["(.)", "(..)", "(...)"].iter().any(|start| segment.starts_with(start)).then_some(INTERCEPTED)
    }
}

/// The file `name` of the route of `segments`. A route that takes the segments that are left is a file of its own.
fn file(segments: &[&str], name: &str) -> String {
    let folder = [&[ROUTES], segments].concat().join("/");
    match (segments.last(), name.strip_prefix("index")) {
        (Some(last), Some(end)) if last.starts_with("[...") || last.starts_with("[[...") => format!("{folder}{end}"),
        _ => format!("{folder}/{name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::placed;
    use crate::react::places::Role;

    #[track_caller]
    fn goes(path: &str, role: Role, to: &str, params: &str) {
        let place = placed(path, false);
        assert_eq!((place.path.as_str(), place.role, place.left), (to, role, None));
        assert_eq!(place.params.unwrap_or_default(), params);
    }

    #[test]
    fn a_page_is_a_file_of_the_routes() {
        goes("app/page.tsx", Role::Page, "src/routes/index.tsx", "");
        goes("src/app/users/[id]/page.tsx", Role::Page, "src/routes/users/[id]/index.tsx", "{ id: string }");
        goes("app/docs/[...path]/page.tsx", Role::Page, "src/routes/docs/[...path].tsx", "{ path: string[] }");
        goes("app/[a-b]/page.tsx", Role::Page, "src/routes/[a-b]/index.tsx", "{ \"a-b\": string }");
        goes("app/(shop)/layout.tsx", Role::Layout, "src/routes/(shop)/_layout.tsx", "");
        goes("app/docs/[[...path]]/page.tsx", Role::Page, "src/routes/docs/[[...path]].tsx", "{ path?: string[] }");
        goes("app/users/[id]/not-found.tsx", Role::Page, "src/routes/users/[id]/_not-found.tsx", "");
        goes("app/@menu/page.tsx", Role::Page, "src/routes/@menu/index.tsx", "");
        goes("app/@menu/default.tsx", Role::Page, "src/routes/@menu/_default.tsx", "");
        goes("app/shop/template.tsx", Role::Layout, "src/routes/shop/_template.tsx", "");
        for name in ["loading", "not-found", "forbidden", "unauthorized"] {
            goes(&format!("app/{name}.tsx"), Role::Page, &format!("src/routes/_{name}.tsx"), "");
        }
        goes("app/api/users/route.ts", Role::Route, "src/routes/api/users/index.ts", "");
    }

    #[test]
    fn any_other_file_is_not_a_route() {
        goes("app/users/table.tsx", Role::Other, "src/app/users/table.tsx", "");
        goes("lib/db.mts", Role::Other, "src/lib/db.ts", "");
        goes("middleware.ts", Role::Middleware, "src/middleware.ts", "");
        assert_eq!(placed("app/actions.ts", true).path, "src/app/actions.server.ts");
        assert_eq!(placed("actions/index.ts", true).path, "src/actions.server.ts");
    }

    #[test]
    fn what_rt_does_not_have_is_left() {
        for path in ["app/@my-menu/page.tsx", "app/(.)photo/page.tsx", "app/error.tsx"] {
            let place = placed(path, false);
            assert!(place.left.is_some(), "{path}");
            assert_eq!(place.path, format!("src/{path}"));
        }
    }
}
