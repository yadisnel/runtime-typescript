//! The options of `tsconfig.json` that rt needs (003 `contracts/project-config.md`): an editor or the official compiler
//! that reads other values sees another program than rt.

use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use rtc_diag::{Code, Diagnostic, Source, Span};

use crate::jsonc::{self, Node, Value};
use crate::templates::TSCONFIG;

/// The code of a `tsconfig.json` that says something else than rt.
pub(crate) const DRIFT: &str = "project::tsconfig-drift";

/// The name of the file.
const FILE: &str = "tsconfig.json";
/// The table of the options.
const OPTIONS: &str = "compilerOptions";
/// The one option that has to be absent or off.
const LEGACY_DECORATORS: &str = "experimentalDecorators";
/// The options whose values are names that TypeScript takes in any case.
const NAMES: [&str; 6] = ["target", "lib", "module", "moduleResolution", "moduleDetection", "jsx"];
/// The options whose values are paths.
const PATHS: [&str; 2] = ["paths", "include"];
/// How many files may extend one another.
const MAX_CHAIN: usize = 32;

/// What `tsconfig.json` changes of the options rt needs, and the file; nothing when the project has none. The file is
/// the source of index `index`.
#[must_use]
pub fn drift(folder: &Path, index: usize) -> Option<(Vec<Diagnostic>, Source)> {
    let text = std::fs::read_to_string(folder.join(FILE)).ok()?;
    let found = check(folder, &text).into_iter().map(|(message, at)| warning(message, index, at)).collect();
    Some((found, Source::project(FILE, text)))
}

/// The text of the `tsconfig.json` of a workspace with one member more: its folders in `include`, and the files that it
/// exports in `paths`. Nothing when it is already there or the file has another form.
#[must_use]
pub fn with_member(text: &str, folder: &str, exports: &[(String, String)]) -> Option<String> {
    let root = jsonc::parse(text).ok()?;
    let include = &root.field("include")?.node;
    let paths = &root.field(OPTIONS)?.node.field("paths")?.node;
    if include.texts().iter().any(|path| path.starts_with(&format!("{folder}/"))) {
        return None;
    }
    let mut folders = String::new();
    for part in ["src", "tests"] {
        // Writing to a string cannot fail.
        let _ = write!(folders, ", \"{folder}/{part}\"");
    }
    let names: Vec<String> =
        exports.iter().map(|(name, file)| format!("\"{name}\": [\"./{folder}/{file}\"]")).collect();
    // The last value of each list, from the end of the file so that the first place stays right.
    let mut places = vec![(last_of(include)?, folders)];
    let field = paths.fields().last()?;
    let line = text.get(..field.span.start)?;
    let indent = &line[line.rfind('\n').map_or(0, |end| end + 1)..];
    let separator = if indent.trim().is_empty() { format!(",\n{indent}") } else { ", ".to_owned() };
    places.push((field.node.span.end, separator.clone() + &names.join(&separator)));
    places.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut out = text.to_owned();
    for (at, new) in places {
        out.insert_str(at, &new);
    }
    jsonc::parse(&out).ok().map(|_| out)
}

/// Where the last value of a list ends.
fn last_of(list: &Node) -> Option<usize> {
    if let Value::List(items) = &list.value { items.last().map(|item| item.span.end) } else { None }
}

fn warning(message: String, file: usize, at: std::ops::Range<usize>) -> Diagnostic {
    let byte = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
    let base = Code::from_name(DRIFT).map(|code| code.diagnostic(message.clone()));
    base.unwrap_or_else(|| Diagnostic::error(DRIFT, message))
        .at(Span { file, start: byte(at.start), end: byte(at.end) }, "")
}

type Found = (String, std::ops::Range<usize>);

fn check(folder: &Path, text: &str) -> Vec<Found> {
    let own = match jsonc::parse(text) {
        Ok(own) if matches!(own.value, Value::Object(_)) => own,
        _ => return vec![(format!("`{FILE}` cannot be read as JSON"), 0..1)],
    };
    let needed = jsonc::parse(TSCONFIG).unwrap_or_else(|_| own.clone());
    let mut found: Vec<Found> = needed
        .field(OPTIONS)
        .iter()
        .flat_map(|options| options.node.fields())
        .filter_map(|field| differs(folder, &own, Some(OPTIONS), &field.name, &field.node))
        .collect();
    if let Some(given) = find(folder, &own, Some(OPTIONS), LEGACY_DECORATORS, MAX_CHAIN)
        && shown(&given.node) != "false"
    {
        found.push(changed(&own, Some(OPTIONS), LEGACY_DECORATORS, &given, "false"));
    }
    found.extend(needed.field("include").and_then(|f| differs(folder, &own, None, "include", &f.node)));
    found
}

/// The value of an option, the folder of the file that gives it and whether that file is the one of the project.
struct Given {
    node: Node,
    folder: PathBuf,
    own: bool,
}

/// The option as TypeScript reads it: of the file, or of the last of those it extends.
fn find(folder: &Path, node: &Node, table: Option<&str>, name: &str, left: usize) -> Option<Given> {
    let holder = table.map_or(Some(node), |table| node.field(table).map(|field| &field.node));
    if let Some(field) = holder.and_then(|holder| holder.field(name)) {
        return Some(Given { node: field.node.clone(), folder: folder.to_path_buf(), own: left == MAX_CHAIN });
    }
    let left = left.checked_sub(1)?;
    let bases = node.field("extends").map(|field| field.node.texts()).unwrap_or_default();
    bases.into_iter().rev().find_map(|base| {
        let (path, base) = read(&folder.join(base))?;
        find(path.parent()?, &base, table, name, left)
    })
}

/// A file that another extends, whose name may leave out `.json`.
fn read(path: &Path) -> Option<(PathBuf, Node)> {
    let mut longer = path.as_os_str().to_owned();
    longer.push(".json");
    let (path, text) = [path.to_path_buf(), PathBuf::from(longer)]
        .into_iter()
        .find_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))?;
    Some((path, jsonc::parse(&text).ok()?))
}

fn differs(folder: &Path, own: &Node, table: Option<&str>, name: &str, needed: &Node) -> Option<Found> {
    let value = shown(needed);
    let Some(given) = find(folder, own, table, name, MAX_CHAIN) else {
        let owner = table.unwrap_or(FILE);
        let at =
            table.and_then(|table| own.field(table)).map_or(own.span.start..own.span.start + 1, |f| f.span.clone());
        return Some((format!("`{owner}` has no `{name}`, and rt compiles with `{value}`"), at));
    };
    let (has, needs) = (comparable(name, &given.node, &given.folder), comparable(name, needed, folder));
    // The members of a workspace add their folders and their names.
    let has_all = || PATHS.contains(&name) && needs.lines().all(|line| has.lines().any(|given| given == line));
    let same = has == needs || has_all();
    (!same).then(|| changed(own, table, name, &given, &value))
}

fn changed(own: &Node, table: Option<&str>, name: &str, given: &Given, needed: &str) -> Found {
    let path = table.map_or(name.to_owned(), |table| format!("{table}.{name}"));
    let base = own.field("extends").map(|field| field.node.span.clone());
    let at = if given.own { given.node.span.clone() } else { base.unwrap_or(0..1) };
    (format!("`{path}` is `{}`, and rt compiles with `{needed}`", shown(&given.node)), at)
}

/// A value in a form where two that mean the same are equal: names in lower case, paths from their folder, and lists
/// and objects in any order.
fn comparable(name: &str, node: &Node, folder: &Path) -> String {
    let mut parts = match &node.value {
        Value::Plain(_) => return shown(node),
        Value::Text(text) if NAMES.contains(&name) => return text.to_lowercase(),
        Value::Text(text) if PATHS.contains(&name) => return normal(&folder.join(text)).display().to_string(),
        Value::Text(text) => return text.clone(),
        Value::List(items) => items.iter().map(|item| comparable(name, item, folder)).collect::<Vec<_>>(),
        Value::Object(fields) => {
            fields.iter().map(|f| format!("{}={}", f.name, comparable(name, &f.node, folder))).collect()
        }
    };
    parts.sort();
    parts.join("\n")
}

/// A path without `.` and `..`.
fn normal(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut out, part| {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
        out
    })
}

/// A value on one line.
fn shown(node: &Node) -> String {
    let list = |parts: Vec<String>| parts.join(", ");
    match &node.value {
        Value::Plain(value) => rt_json_core::to_string(value).unwrap_or_default(),
        Value::Text(text) => format!("\"{text}\""),
        Value::List(items) => format!("[{}]", list(items.iter().map(shown).collect())),
        Value::Object(fields) => {
            format!("{{ {} }}", list(fields.iter().map(|f| format!("\"{}\": {}", f.name, shown(&f.node))).collect()))
        }
    }
}
