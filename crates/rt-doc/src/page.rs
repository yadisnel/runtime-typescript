//! What every page has: its names, its frame and the links that go from one to another.

use std::collections::HashSet;
use std::fmt::Write as _;

use rtc_content::escaped;

use crate::package::{Item, ModuleDoc, Package};

/// The file of the page of each module.
#[derive(Clone, Debug)]
pub struct Pages {
    files: Vec<(String, String)>,
}

impl Pages {
    /// The names of the pages of a project. Two modules never have the same one.
    #[must_use]
    pub fn of(package: &Package) -> Self {
        let mut taken = HashSet::from(["index".to_owned()]);
        let one = |module: &ModuleDoc| {
            let plain = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' };
            let name: String = module.name.chars().map(plain).collect();
            let name = name.trim_matches('-').to_owned();
            let mut file = name.clone();
            let mut count = 1;
            while !taken.insert(file.clone()) {
                count += 1;
                file = format!("{name}-{count}");
            }
            (module.name.clone(), format!("{file}.html"))
        };
        Self { files: package.modules.iter().map(one).collect() }
    }

    /// The page of a module; the first one for a module without any.
    #[must_use]
    pub fn file(&self, module: &str) -> &str {
        self.files.iter().find(|(name, _)| name == module).map_or("index.html", |(_, file)| file)
    }
}

/// Where the text of a page is, which says where its links go.
#[derive(Clone, Copy)]
pub(crate) struct Around<'p> {
    pub package: &'p Package,
    pub pages: &'p Pages,
    pub module: &'p ModuleDoc,
}

impl Around<'_> {
    /// Where the documentation of a name is; none when it is not known or there are several.
    pub fn place(&self, name: &str) -> Option<String> {
        let whole = name.split('.').next().unwrap_or(name);
        let module = self.package.place_of(name, self.module).or_else(|| self.package.place_of(whole, self.module))?;
        let has = |item: &Item| item.name == name || item.members.iter().any(|member| member.name == name);
        let known = if module.items.iter().any(has) { name } else { whole };
        Some(format!("{}#{known}", self.pages.file(&module.name)))
    }

    /// A signature as HTML, with a link in each type that has documentation; `own` is the name that it declares.
    pub fn signature(&self, signature: &str, own: &str) -> String {
        let mut out = String::new();
        let mut rest = signature;
        while let Some(at) = rest.find(is_part) {
            let end = rest[at..].find(|c| !is_part(c)).map_or(rest.len(), |length| at + length);
            let (before, word) = (&rest[..at], &rest[at..end]);
            out.push_str(&escaped(before));
            let place = self.place(word).filter(|_| word != own && !before.ends_with('.'));
            out.push_str(&place.map_or_else(|| escaped(word), |place| link(&place, &escaped(word))));
            rest = &rest[end..];
        }
        out + &escaped(rest)
    }
}

/// Whether a name may have a character.
fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// A link, whose text is HTML.
pub(crate) fn link(place: &str, html: &str) -> String {
    format!("<a href=\"{}\">{html}</a>", escaped(place))
}

/// A page: `title` is text, and `main` is HTML. `current` is the module that it is of.
pub(crate) fn whole(package: &Package, pages: &Pages, (title, current): (&str, Option<&str>), main: &str) -> String {
    let name = if package.name.is_empty() { "Documentation" } else { &package.name };
    let mut modules = String::new();
    for module in &package.modules {
        let is_here = if current == Some(&module.name) { " aria-current=\"page\"" } else { "" };
        let (file, shown) = (escaped(pages.file(&module.name)), escaped(&module.name));
        let _ = writeln!(modules, "<li><a href=\"{file}\"{is_here}>{shown}</a></li>");
    }
    let (name, title) = (escaped(name), escaped(title));
    let title = if title == name { title } else { format!("{title} · {name}") };
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n\
         <link rel=\"stylesheet\" href=\"style.css\">\n<script src=\"search.js\" defer></script>\n</head>\n<body>\n\
         <header class=\"top\">\n<form data-search hidden role=\"search\">\n\
         <input type=\"search\" placeholder=\"Search by name\" aria-label=\"Search by name\">\n</form>\n\
         <ul class=\"results\" data-results hidden></ul>\n<p data-none hidden>No name has that text.</p>\n</header>\n\
         <div class=\"whole\">\n<nav aria-label=\"Modules\">\n<a class=\"home\" href=\"index.html\">{name}</a>\n\
         <details open>\n<summary>Modules</summary>\n<ul>\n{modules}</ul>\n</details>\n</nav>\n\
         <main>\n{main}</main>\n</div>\n</body>\n</html>\n"
    )
}
