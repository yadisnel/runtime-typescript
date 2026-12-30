//! From the files of a project of Remix to those of the new one.

use rtc_swc::ast::{ModuleDecl, ModuleItem};

use crate::place::moved;
use crate::react::places::{Place, Role, params};
use crate::source::Read;

const ROUTES: &str = "app/routes/";
const NEW: &str = "src/routes";
const INDEX: &str = "_index";
/// The name of what is left of an address, which Remix calls `*`.
const REST: &str = "[...splat]";
/// The files of a folder of `app/routes/` that are its route.
const OF_FOLDER: [&str; 2] = ["route", "index"];

const OPTIONAL: &str = "a part of an address of rt is there always: write a file for each address";
const ENTRY: &str = "rt starts the server and the browser itself: what you added to it goes to `src/main.ts`";

/// The parts of the name of a route, as they are written.
type Id = Vec<String>;

/// The routes of the old project.
pub struct Routes(Vec<Id>);

/// The parts of a name between its dots, those inside `[]` aside.
fn parts(name: &str) -> Id {
    let mut out = vec![String::new()];
    let mut is_escaped = false;
    for c in name.chars() {
        is_escaped = c == '[' || is_escaped && c != ']';
        if c == '.' && !is_escaped {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// The name of the route in the file at `path`, and the end of the file; nothing when it is not a route.
fn route(path: &str) -> Option<(Id, &str)> {
    let inside = path.strip_prefix(ROUTES)?;
    let end = [".tsx", ".ts"].into_iter().find(|end| inside.ends_with(end))?;
    let stem = inside.strip_suffix(end)?;
    let name = match stem.split_once('/') {
        None => stem,
        Some((folder, file)) => OF_FOLDER.contains(&file).then_some(folder)?,
    };
    Some((parts(name), end))
}

/// The text of a part without the brackets around what is written as it is.
fn plain(part: &str) -> String {
    part.replace(['[', ']'], "")
}

fn exports_by_default(module: &Read<'_>) -> bool {
    let is_default = |item: &ModuleItem| {
        matches!(item, ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(_) | ModuleDecl::ExportDefaultExpr(_)))
    };
    module.ast.body.iter().any(is_default)
}

impl Routes {
    pub fn of<'a>(paths: impl Iterator<Item = &'a str>) -> Self {
        Self(paths.filter_map(route).map(|(id, _)| id).collect())
    }

    /// Whether other routes go inside the one of `id`.
    fn is_layout(&self, id: &[String]) -> bool {
        self.0.iter().any(|other| other.len() > id.len() && other.starts_with(id))
    }

    /// The folders of rt for the parts of a route.
    fn folders(&self, id: &[String]) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for (at, part) in id.iter().enumerate() {
            if part.starts_with('(') {
                return None;
            }
            if part == "$" {
                out.push(REST.to_owned());
            } else if let Some(name) = part.strip_prefix('$') {
                out.push(match name.split_once('[') {
                    // What goes after a parameter in the same part has no place in a name of rt.
                    Some(_) => return None,
                    None => format!("[{name}]"),
                });
            } else if let Some(name) = part.strip_prefix('_') {
                out.push(format!("({name})"));
            } else if let Some(name) = part.strip_suffix('_') {
                // It is out of the layout of that name, which goes around all that is in its folder.
                let around: Id = id[..at].iter().cloned().chain([name.to_owned()]).collect();
                out.extend((self.0.contains(&around) && self.is_layout(&around)).then(|| format!("({part})")));
                out.push(plain(name));
            } else {
                out.push(plain(part));
            }
        }
        Some(out)
    }

    /// Where a file goes.
    pub fn placed(&self, module: &Read<'_>) -> Place {
        let path = module.path;
        let other = Place { path: moved(path), role: Role::Other, params: None, left: None };
        if ["app/entry.client.tsx", "app/entry.server.tsx"].contains(&path) {
            return Place { left: Some(ENTRY), ..other };
        }
        if path == "app/root.tsx" {
            return Place { path: format!("{NEW}/_layout.tsx"), role: Role::Layout, ..other };
        }
        let Some((id, end)) = route(path) else { return other };
        let is_index = id.last().is_some_and(|part| part == INDEX);
        let own = if is_index { &id[..id.len() - 1] } else { &id[..] };
        let Some(folders) = self.folders(own) else { return Place { left: Some(OPTIONAL), ..other } };
        let segments: Vec<&str> = folders.iter().map(String::as_str).collect();
        let folder = [&[NEW], segments.as_slice()].concat().join("/");
        let params = params(&segments);
        let (role, path) = if !exports_by_default(module) {
            (Role::Route, if is_index { format!("{folder}/index.ts") } else { format!("{folder}.ts") })
        } else if is_index {
            (Role::Page, format!("{folder}/index{end}"))
        } else if self.is_layout(&id) {
            (Role::Layout, format!("{folder}/_layout{end}"))
        } else {
            (Role::Page, format!("{folder}{end}"))
        };
        Place { path, role, params, left: None }
    }

    /// The files of the addresses of the layouts that no route gives.
    pub fn alone(&self) -> impl Iterator<Item = String> {
        let is_alone = |id: &&Id| {
            let index: Id = id.iter().cloned().chain([INDEX.to_owned()]).collect();
            self.is_layout(id) && !self.0.contains(&index) && id.last().is_some_and(|part| !part.starts_with('_'))
        };
        let folders = self.0.iter().filter(is_alone).filter_map(|id| self.folders(id));
        folders.map(|folders| format!("{NEW}/{}/index.tsx", folders.join("/")))
    }
}

#[cfg(test)]
mod tests {
    use super::Routes;
    use crate::File;
    use crate::react::places::Place;
    use crate::source::read;

    const PAGE: &str = "export default function Page() {}\n";

    fn placed(path: &str, text: &str, others: &[&str]) -> Place {
        let routes = Routes::of(others.iter().copied().chain([path]));
        let file = File { path: path.to_owned(), text: text.to_owned() };
        routes.placed(&read(&file).expect("a right file"))
    }

    #[track_caller]
    fn goes(name: &str, to: &str, params: Option<&str>, others: &[&str]) {
        let place = placed(&format!("app/routes/{name}"), PAGE, others);
        assert_eq!((place.path.as_str(), place.params.as_deref()), (format!("src/routes/{to}").as_str(), params));
    }

    #[test]
    fn each_name_is_a_path_of_folders() {
        let books = ["app/routes/books.tsx", "app/routes/books._index.tsx", "app/routes/_shop.cart.tsx"];
        goes("_index.tsx", "index.tsx", None, &books);
        goes("about.tsx", "about.tsx", None, &books);
        goes("books.tsx", "books/_layout.tsx", None, &books);
        goes("books._index.tsx", "books/index.tsx", None, &books);
        goes("books.$id.tsx", "books/[id].tsx", Some("{ id: string }"), &books);
        goes("books_.new.tsx", "(books_)/books/new.tsx", None, &books);
        goes("films_.new.tsx", "films/new.tsx", None, &books);
        goes("_shop.tsx", "(shop)/_layout.tsx", None, &books);
        goes("_shop.cart.tsx", "(shop)/cart.tsx", None, &books);
        goes("files.$.tsx", "files/[...splat].tsx", Some("{ splat: string[] }"), &books);
        goes("$.tsx", "[...splat].tsx", Some("{ splat: string[] }"), &books);
        goes("a.b[.c]/route.tsx", "a/b.c.tsx", None, &books);
        goes("a/index.tsx", "a.tsx", None, &books);
    }

    #[test]
    fn a_route_without_a_component_is_an_endpoint() {
        let place = placed("app/routes/api.books[.json].tsx", "export const loader = () => 1;\n", &[]);
        assert_eq!(place.path, "src/routes/api/books.json.ts");
        let place = placed("app/routes/api._index.ts", "export const loader = () => 1;\n", &[]);
        assert_eq!(place.path, "src/routes/api/index.ts");
    }

    #[test]
    fn some_names_have_no_place() {
        for name in ["($lang).about.tsx", "books.$id[.pdf].tsx"] {
            let place = placed(&format!("app/routes/{name}"), PAGE, &[]);
            assert!(place.left.is_some() && place.path == format!("src/app/routes/{name}"), "{place:?}");
        }
        assert!(placed("app/entry.client.tsx", PAGE, &[]).left.is_some());
        assert_eq!(placed("app/routes/a/part.tsx", PAGE, &[]).path, "src/app/routes/a/part.tsx");
        assert_eq!(placed("app/root.tsx", PAGE, &[]).path, "src/routes/_layout.tsx");
    }

    #[test]
    fn the_address_of_a_layout_without_an_index_has_a_page() {
        let alone = |paths: &[&str]| Routes::of(paths.iter().copied()).alone().collect::<Vec<_>>();
        assert_eq!(alone(&["app/routes/a.tsx", "app/routes/a.b.tsx"]), ["src/routes/a/index.tsx"]);
        assert!(alone(&["app/routes/a.tsx", "app/routes/a._index.tsx"]).is_empty());
        assert!(alone(&["app/routes/_a.tsx", "app/routes/_a.b.tsx"]).is_empty());
    }
}
