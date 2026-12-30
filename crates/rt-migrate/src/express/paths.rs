//! From the paths of Express to the files of `src/routes/`, and from the files of the old project to the new one.

/// The path of a route in rt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// Its file, or its folder for a middleware.
    pub file: String,
    /// The type of its parameters; none when it has no parameter.
    pub params: Option<String>,
}

/// The folder of the old project whose files would be routes in the new one, and its new name.
const ROUTES: &str = "routes/";
const HANDLERS: &str = "handlers/";
const SOURCE: &str = "src/";

fn is_plain(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~'))
}

fn is_name(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit())
        && !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The route of the path `path`; nothing for a pattern that no file name has, such as `/a(b)?`.
pub fn route(path: &str) -> Option<Route> {
    let (mut names, mut params) = (Vec::new(), Vec::new());
    let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();
    for (at, segment) in segments.iter().enumerate() {
        let is_last = at + 1 == segments.len();
        if let Some(name) = segment.strip_prefix(':').filter(|name| is_name(name)) {
            names.push(format!("[{name}]"));
            params.push(format!("{name}: string"));
        } else if let Some(name) =
            segment.strip_prefix('*').filter(|name| is_last && (name.is_empty() || is_name(name)))
        {
            let name = if name.is_empty() { "path" } else { name };
            names.push(format!("[...{name}]"));
            params.push(format!("{name}: string[]"));
        } else if is_plain(segment) {
            names.push((*segment).to_owned());
        } else {
            return None;
        }
    }
    let end = if names.last().is_some_and(|name| name.starts_with('[')) { ".ts" } else { "/index.ts" };
    let folder = [vec!["src/routes".to_owned()], names].concat().join("/");
    let params = (!params.is_empty()).then(|| format!("{{ {} }}", params.join("; ")));
    Some(Route { file: format!("{folder}{end}"), params })
}

/// The folder of the routes under `prefix`.
pub fn folder(prefix: &str) -> Option<String> {
    let Route { file, .. } = route(prefix)?;
    let end = if file.ends_with("/index.ts") { "/index.ts" } else { ".ts" };
    // The first middleware of all is next to the folder of the routes.
    let folder = file.strip_suffix(end)?;
    Some(if folder == "src/routes" { "src".to_owned() } else { folder.to_owned() })
}

/// Two paths of Express, one inside the other.
pub fn joined(prefix: &str, path: &str) -> String {
    let whole = format!("{}/{}", prefix.trim_end_matches('/'), path.trim_start_matches('/'));
    if whole.len() > 1 { whole.trim_end_matches('/').to_owned() } else { whole }
}

/// Where a file of the old project goes. `is_main` says that it makes the application.
pub fn placed(path: &str, is_main: bool) -> String {
    let own = path.strip_prefix(SOURCE).unwrap_or(path);
    let own = own.strip_suffix(".mts").map_or_else(|| own.to_owned(), |stem| format!("{stem}.ts"));
    if is_main {
        return "src/app.ts".to_owned();
    }
    match own.strip_prefix(ROUTES) {
        Some(rest) => format!("{SOURCE}{HANDLERS}{rest}"),
        // The steps of the whole program are there.
        None if own == "middleware.ts" => format!("{SOURCE}{HANDLERS}{own}"),
        None => format!("{SOURCE}{own}"),
    }
}

/// The specifier that a file at `from` has for the one at `to`.
pub fn specifier(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let folder = &from[..from.len() - 1];
    let shared = folder.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = "../".repeat(folder.len() - shared);
    let start = if up.is_empty() { "./" } else { &up };
    format!("{start}{}", to[shared..].join("/"))
}

/// The file that `specifier` names from the file at `from`, among the ones that `is_there` knows.
pub fn resolved(from: &str, specifier: &str, is_there: impl Fn(&str) -> bool) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    let stem = path.strip_suffix(".js").unwrap_or(&path);
    let ends = ["", ".ts", ".mts", ".tsx", "/index.ts"];
    ends.iter().map(|end| format!("{stem}{end}")).find(|path| is_there(path))
}

#[cfg(test)]
mod tests {
    use super::{Route, folder, joined, placed, resolved, route, specifier};

    #[test]
    fn a_path_is_a_file_of_the_routes() {
        let of = |path| route(path).map(|Route { file, params }| (file, params.unwrap_or_default()));
        let some = |file: &str, params: &str| Some((file.to_owned(), params.to_owned()));
        assert_eq!(of("/"), some("src/routes/index.ts", ""));
        assert_eq!(of("/users/"), some("src/routes/users/index.ts", ""));
        assert_eq!(of("/users/:id"), some("src/routes/users/[id].ts", "{ id: string }"));
        assert_eq!(of("/a/:b/c/:d"), some("src/routes/a/[b]/c/[d].ts", "{ b: string; d: string }"));
        assert_eq!(of("/files/*"), some("src/routes/files/[...path].ts", "{ path: string[] }"));
        assert_eq!(of("/files/*rest"), some("src/routes/files/[...rest].ts", "{ rest: string[] }"));
        for path in ["/a?", "/:id(\\d+)", "/:", "/*/b", "/a b"] {
            assert_eq!(of(path), None, "{path}");
        }
    }

    #[test]
    fn a_middleware_is_in_the_folder_of_its_prefix() {
        assert_eq!(folder("").as_deref(), Some("src"));
        assert_eq!(folder("/users").as_deref(), Some("src/routes/users"));
        assert_eq!(folder("/users/:id").as_deref(), Some("src/routes/users/[id]"));
        assert_eq!(folder("/a?"), None);
        assert_eq!(joined("/api/", "/users"), "/api/users");
        assert_eq!(joined("", "/"), "/");
        assert_eq!(joined("/users", "/"), "/users");
    }

    #[test]
    fn a_file_goes_to_the_source_folder() {
        assert_eq!(placed("src/routes/users.ts", false), "src/handlers/users.ts");
        assert_eq!(placed("routes/users.mts", false), "src/handlers/users.ts");
        assert_eq!(placed("db.ts", false), "src/db.ts");
        assert_eq!(placed("src/middleware.ts", false), "src/handlers/middleware.ts");
        assert_eq!(placed("src/server.ts", true), "src/app.ts");
    }

    #[test]
    fn an_import_follows_its_file() {
        assert_eq!(specifier("src/routes/users/[id].ts", "src/handlers/users.ts"), "../../handlers/users.ts");
        assert_eq!(specifier("src/app.ts", "src/db.ts"), "./db.ts");
        let there = |path: &str| ["src/db.ts", "src/users/index.ts"].contains(&path);
        assert_eq!(resolved("src/routes/a.ts", "../db", there).as_deref(), Some("src/db.ts"));
        assert_eq!(resolved("src/app.ts", "./db.js", there).as_deref(), Some("src/db.ts"));
        assert_eq!(resolved("src/app.ts", "./users", there).as_deref(), Some("src/users/index.ts"));
        assert_eq!(resolved("src/app.ts", "../../db", there), None);
        assert_eq!(resolved("src/app.ts", "./other", there), None);
    }
}
