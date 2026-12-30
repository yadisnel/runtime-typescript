//! From the files of the `pages/` of a project of Next.js to those of the new one.

use crate::File;
use crate::place::moved;
use crate::react::places::{Place, Role, params};

const ROUTES: &str = "src/routes";
/// The folder of the pages when `app/` has its own around it. Its name is in no address.
const GROUP: &str = "src/routes/(pages)";
/// What goes around every page and gets nothing of the document.
const APP: &str = "_app.tsx";
const DOCUMENT: &str = "_document.tsx";

const ERROR: &str = "write an `_error.tsx`, which gets the error and `ctx`";
const TWICE: &str = "the layout of `app/` is the document of every page of rt: write there what this one adds";

/// The document that Next.js writes when the project does not say another one.
const DEFAULT: &str = "import type { JSX } from \"rt:ui\";\n\nexport default function Layout({ children }: { children: \
    JSX.Element }): JSX.Element {\n  return (\n    <html>\n      <head>\n        <meta charset=\"utf-8\" />\n        <meta \
    name=\"viewport\" content=\"width=device-width\" />\n      </head>\n      <body>{children}</body>\n    </html>\n  \
    );\n}\n";

/// The Pages Router of a project.
#[derive(Clone, Copy)]
pub struct Pages {
    /// Whether the project has a layout of the App Router around everything.
    has_layout: bool,
    has_document: bool,
}

/// The path of a file from the folder of the sources.
fn own(path: &str) -> &str {
    path.strip_prefix("src/").unwrap_or(path)
}

impl Pages {
    /// The one of a project with the files `paths`; nothing when it has no `pages/`.
    pub fn of<'a>(paths: impl Iterator<Item = &'a str>) -> Option<Self> {
        let paths: Vec<&str> = paths.map(own).collect();
        let has = |path: &str| paths.contains(&path);
        let is_there = paths.iter().any(|path| path.starts_with("pages/"));
        is_there.then(|| Self { has_layout: has("app/layout.tsx"), has_document: has("pages/_document.tsx") })
    }

    /// The layout with the document, when the old project leaves it to Next.js.
    pub fn document(self) -> Option<File> {
        let is_needed = !self.has_layout && !self.has_document;
        is_needed.then(|| File { path: format!("{ROUTES}/_layout.tsx"), text: DEFAULT.to_owned() })
    }

    /// Where a file of `pages/` goes; nothing for another one.
    pub fn placed(self, path: &str) -> Option<Place> {
        let inside = own(path).strip_prefix("pages/")?;
        let folder = if self.has_layout { GROUP } else { ROUTES };
        let other = Place { path: moved(path), role: Role::Other, params: None, left: None };
        let to = |role: Role, name: &str| Place { path: format!("{folder}/{name}"), role, ..other.clone() };
        Some(match inside {
            APP => to(Role::Layout, "_template.tsx"),
            DOCUMENT if self.has_layout => Place { left: Some(TWICE), ..other },
            DOCUMENT => to(Role::Layout, "_layout.tsx"),
            "404.tsx" => to(Role::Page, "_not-found.tsx"),
            "500.tsx" | "_error.tsx" => Place { left: Some(ERROR), ..other },
            _ => {
                let Some((stem, end)) = inside.rsplit_once('.') else { return Some(other) };
                let segments: Vec<&str> = stem.split('/').collect();
                let place = if stem.starts_with("api/") {
                    to(Role::Route, &format!("{stem}.ts"))
                } else if end == "tsx" {
                    to(Role::Page, inside)
                } else {
                    return Some(other);
                };
                Place { params: params(&segments), ..place }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Pages;
    use crate::react::places::Role;

    fn pages(others: &[&str]) -> Pages {
        Pages::of(others.iter().copied().chain(["src/pages/index.tsx"])).expect("a project with pages")
    }

    #[test]
    fn each_file_is_the_page_of_its_path() {
        let goes = |path: &str| {
            let place = pages(&[]).placed(path).expect("a file of `pages/`");
            assert!(place.left.is_none(), "{place:?}");
            (place.role, place.path, place.params.unwrap_or_default())
        };
        let route = |role: Role, path: &str, params: &str| (role, format!("src/routes/{path}"), params.to_owned());
        assert_eq!(goes("pages/index.tsx"), route(Role::Page, "index.tsx", ""));
        assert_eq!(goes("src/pages/a/[id].tsx"), route(Role::Page, "a/[id].tsx", "{ id: string }"));
        assert_eq!(goes("pages/a/[...rest].tsx"), route(Role::Page, "a/[...rest].tsx", "{ rest: string[] }"));
        assert_eq!(goes("pages/api/a/[id].ts"), route(Role::Route, "api/a/[id].ts", "{ id: string }"));
        assert_eq!(goes("pages/api/a.tsx"), route(Role::Route, "api/a.ts", ""));
        assert_eq!(goes("pages/_app.tsx"), route(Role::Layout, "_template.tsx", ""));
        assert_eq!(goes("pages/_document.tsx"), route(Role::Layout, "_layout.tsx", ""));
        assert_eq!(goes("pages/404.tsx"), route(Role::Page, "_not-found.tsx", ""));
        assert_eq!(goes("pages/a/data.ts"), (Role::Other, "src/pages/a/data.ts".to_owned(), String::new()));
    }

    #[test]
    fn the_layout_of_the_app_router_is_the_document_of_all() {
        let both = pages(&["app/layout.tsx"]);
        assert_eq!(both.placed("pages/a.tsx").expect("a page").path, "src/routes/(pages)/a.tsx");
        assert!(both.placed("pages/_document.tsx").expect("a page").left.is_some());
        assert!(both.document().is_none());
        assert!(pages(&["src/pages/_document.tsx"]).document().is_none());
        assert_eq!(pages(&[]).document().expect("a layout").path, "src/routes/_layout.tsx");
    }

    #[test]
    fn some_files_have_no_place() {
        for name in ["_error", "500"] {
            assert!(pages(&[]).placed(&format!("pages/{name}.tsx")).expect("a page").left.is_some());
        }
        assert!(pages(&[]).placed("lib/pages/a.tsx").is_none());
        assert!(Pages::of(["app/page.tsx"].into_iter()).is_none());
    }
}
