//! Which module of the program each import leads to.

use std::collections::HashMap;

/// The extensions an import without one may name, in the order the official compiler tries them.
const EXTENSIONS: [&str; 4] = ["", ".ts", ".tsx", "/index.ts"];

/// The modules the imports of a program lead to: found by the names of the files, or already resolved by the module
/// graph, which has reported the imports that lead nowhere.
#[derive(Clone, Debug)]
pub(crate) enum Links {
    /// The paths of the files, and the index of each one without the `/` it may start with.
    Names(Vec<String>, HashMap<String, usize>),
    /// The module of each specifier, for each file, and the order in which the graph says that the files run.
    Resolved(Vec<HashMap<String, usize>>, Option<Vec<usize>>),
}

impl Links {
    /// The links of a program whose files have these names.
    pub fn of_names(names: Vec<String>) -> Self {
        let mut index = HashMap::new();
        for (i, name) in names.iter().enumerate() {
            index.entry(name.trim_start_matches('/').to_owned()).or_insert(i);
        }
        Self::Names(names, index)
    }

    /// Adds a module named `name`, whose specifiers lead where `imports` says.
    pub fn push(&mut self, name: &str, imports: HashMap<String, usize>) {
        match self {
            Self::Names(names, index) => {
                index.entry(name.to_owned()).or_insert(names.len());
                names.push(name.to_owned());
                // A specifier that is no name of a file: what the module of the application calls `src/main.ts`.
                let bare = imports.into_iter().filter(|(specifier, _)| specifier.starts_with(LIBRARY));
                for (specifier, target) in bare {
                    index.entry(format!("{specifier}.ts")).or_insert(target);
                }
            }
            Self::Resolved(of_file, _) => of_file.push(imports),
        }
    }

    /// Makes `specifier` lead from the file `from` to the module `target`, in a program that has a module graph.
    pub fn lead(&mut self, from: usize, specifier: &str, target: usize) {
        if let Self::Resolved(of_file, _) = self {
            of_file[from].insert(specifier.to_owned(), target);
        }
    }

    /// Whether an import that leads nowhere is still to be reported.
    pub const fn reports_missing(&self) -> bool {
        matches!(self, Self::Names(..))
    }

    /// Where the specifiers of `file` lead, in a program that has a module graph.
    pub fn of_file(&self, file: usize) -> Option<&HashMap<String, usize>> {
        match self {
            Self::Resolved(of_file, _) => of_file.get(file),
            Self::Names(..) => None,
        }
    }

    /// The order in which the module graph says that the files run.
    pub fn order(&self) -> Option<&[usize]> {
        match self {
            Self::Resolved(_, order) => order.as_deref(),
            Self::Names(..) => None,
        }
    }

    /// The module `specifier` names from the file `from`.
    pub fn target(&self, from: usize, specifier: &str) -> Option<usize> {
        match self {
            Self::Names(names, index) => by_name(index, &names[from], specifier),
            Self::Resolved(of_file, _) => of_file[from].get(specifier).copied(),
        }
    }
}

/// What the names of the modules of the standard library begin with.
pub(crate) const LIBRARY: &str = "rt:";

/// Relative specifiers only, with or without an extension, a `.js` one standing for `.ts`.
fn by_name(index: &HashMap<String, usize>, from: &str, specifier: &str) -> Option<usize> {
    // A path from the root of the file system (`/lib/values`) is outside the project, as the official compiler
    // reads it.
    if specifier.starts_with('/') {
        return None;
    }
    let relative = [".", ".."].contains(&specifier) || specifier.starts_with("./") || specifier.starts_with("../");
    if !relative {
        // A module of the standard library (`rt:ui/jsx-runtime`) is the program's file of that name; any other bare
        // name is a package, which the official compiler looks for in `node_modules` and never in the program.
        if !specifier.starts_with(LIBRARY) {
            return None;
        }
        let of = |extension: &&str| index.get(&format!("{specifier}{extension}")).copied();
        return [".d.ts", ".ts", ".tsx"].iter().filter_map(of).min();
    }
    // The folders of the standard library are together: `../lang/x.ts` in `rt:web/` is in `rt:lang/`.
    let (root, from) = from.strip_prefix(LIBRARY).map_or(("", from), |inside| (LIBRARY, inside));
    let mut parts: Vec<&str> =
        from.split('/').collect::<Vec<_>>().split_last().map(|(_, dir)| dir.to_vec()).unwrap_or_default();
    for part in specifier.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = format!("{root}{}", parts.join("/").trim_start_matches('/'));
    // `.`, `..` and a path that ends in `/` name a folder: its `index.ts`.
    if specifier.ends_with('/') || specifier.rsplit('/').next().is_some_and(|last| last == "." || last == "..") {
        let name = if joined == root { format!("{root}index.ts") } else { format!("{joined}/index.ts") };
        return index.get(&name).copied();
    }
    // `.mjs` and `.cjs` name the module compiled from a `.mts` or a `.cts`.
    let written = [(".js", ".ts"), (".mjs", ".mts"), (".cjs", ".cts")];
    let source = written.iter().find_map(|(built, own)| joined.strip_suffix(built).map(|s| format!("{s}{own}")));
    let stem = source.unwrap_or_else(|| joined.clone());
    [&stem, &joined]
        .iter()
        .flat_map(|base| EXTENSIONS.iter().map(move |extension| format!("{base}{extension}")))
        .find_map(|name| index.get(&name).copied())
}
