//! The content of a project (069): the files of its collections as code that the rest of the compiler reads like any
//! other. A module that calls `defineCollection` has at its end a function with the entries of each call, and a text of
//! MDX is the module of its component, called as the text with `.tsx` after it.

mod collections;
mod pages;
mod places;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use rt_json_core::Value;
use rtc_content::{Options, Tags};
use rtc_diag::Code;
use rtc_resolve::provider::{Entry, SourceProvider};

use crate::manifest::Manifest;

pub use places::Places;
pub(crate) use places::{joined, placed};

/// What the name of a module made from a text has after that of the text.
const MADE: &str = ".tsx";
const MARKDOWN: &str = ".md";
const MDX: &str = ".mdx";

/// The files of a build with the code of its content.
pub(crate) struct Content<'a> {
    files: &'a (dyn SourceProvider + Sync),
    /// The folder of the project.
    project: &'a str,
    options: Options,
    found: Mutex<Found>,
}

/// What was read of the content. The paths are those in the project.
#[derive(Debug, Default)]
struct Found {
    /// The modules made from a text.
    pages: BTreeMap<String, pages::Page>,
    /// Where each module with collections has its calls.
    tails: BTreeMap<String, collections::Tail>,
    wrong: Vec<Wrong>,
}

/// Something of the content that is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Wrong {
    code: Code,
    message: String,
    /// The file, by its path in the project.
    path: String,
    text: String,
    /// The bytes of the file where it is.
    at: (usize, usize),
}

impl Wrong {
    /// Something wrong in a line of a file, from 1.
    fn in_line(code: Code, message: &str, (path, text): (&str, &str), line: usize) -> Self {
        let (path, text) = (path.to_owned(), text.to_owned());
        Self { code, message: message.to_owned(), path, at: line_of(&text, line), text }
    }
}

impl fmt::Debug for Content<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Content").field("project", &self.project).finish_non_exhaustive()
    }
}

impl<'a> Content<'a> {
    pub(crate) fn new(files: &'a (dyn SourceProvider + Sync), project: &'a str, manifest: &Manifest) -> Self {
        let tags = if manifest.on("content.allow_html") { Tags::Html } else { Tags::Shown };
        let options = Options { tags, colours: true, ..Options::default() };
        Self { files, project, options, found: Mutex::default() }
    }

    fn found(&self, change: impl FnOnce(&mut Found)) {
        change(&mut self.found.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// The text of a file of the project; none when it does not exist.
    fn text(&self, path: &str) -> Option<String> {
        Some(crate::analysis::readable(&self.files.read(&format!("{}/{path}", self.project))?))
    }

    /// The path in the project of a file.
    fn inside<'p>(&self, path: &'p str) -> Option<&'p str> {
        path.strip_prefix(self.project)?.strip_prefix('/')
    }

    /// The text that a module of this name is made from, unless a file has the name.
    fn made_from<'p>(&self, path: &'p str) -> Option<&'p str> {
        let text = path.strip_suffix(MADE).filter(|text| is_page(text))?;
        self.inside(path)?;
        self.files.real_path(path).is_none().then_some(text)
    }
}

/// Whether a file is a text that may be a module.
fn is_page(path: &str) -> bool {
    path.ends_with(MARKDOWN) || path.ends_with(MDX)
}

impl SourceProvider for Content<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(text) = self.made_from(path) {
            return Some(self.page(self.inside(text)?)?.into_bytes());
        }
        let bytes = self.files.read(path)?;
        match self.inside(path) {
            Some(inside) if collections::may_have(inside, &bytes) => Some(self.with_entries(inside, bytes)),
            _ => Some(bytes),
        }
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        let mut entries = self.files.entries(dir)?;
        if dir == self.project || self.inside(dir).is_some() {
            let pages = entries.iter().filter(|entry| !entry.dir && is_page(&entry.name));
            let made: Vec<String> = pages.map(|entry| format!("{}{MADE}", entry.name)).collect();
            let made = made.into_iter().filter(|name| entries.iter().all(|entry| entry.name != *name));
            let made: Vec<Entry> = made.map(|name| Entry { name, dir: false }).collect();
            entries.extend(made);
        }
        Some(entries)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        match self.made_from(path) {
            Some(text) => Some(format!("{}{MADE}", self.files.real_path(text)?)),
            None => self.files.real_path(path),
        }
    }
}

/// `text` as a literal of the code.
fn quoted(text: &str) -> String {
    json(&Value::String(text.to_owned()))
}

/// `value` as a text of JSON. Only a number may have none, and those of a text all have one.
fn json(value: &Value) -> String {
    rt_json_core::to_string(value).unwrap_or_else(|_| "null".to_owned())
}

/// The bytes of a line of `text`, from 1, without its end.
fn line_of(text: &str, line: usize) -> (usize, usize) {
    let start = text.split_inclusive('\n').take(line.saturating_sub(1)).map(str::len).sum::<usize>().min(text.len());
    let end = text[start..].find('\n').map_or(text.len(), |length| start + length);
    (start, end)
}

/// What an import of `to` writes in the module `from`, both paths in the project.
fn specifier(from: &str, to: &str) -> String {
    let folders: Vec<&str> = from.split('/').collect();
    let mut parts: Vec<&str> = to.split('/').collect();
    let mut folders = &folders[..folders.len() - 1];
    while parts.len() > 1 && folders.first() == Some(&parts[0]) {
        folders = &folders[1..];
        parts.remove(0);
    }
    let up = if folders.is_empty() { "./".to_owned() } else { "../".repeat(folders.len()) };
    format!("{up}{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::{line_of, specifier};

    #[test]
    fn an_import_goes_from_the_folder_of_its_module() {
        assert_eq!(specifier("src/lib/posts.ts", "content/blog/a.mdx.tsx"), "../../content/blog/a.mdx.tsx");
        assert_eq!(specifier("posts.ts", "content/a.mdx.tsx"), "./content/a.mdx.tsx");
        assert_eq!(specifier("content/posts.ts", "content/blog/a.mdx.tsx"), "./blog/a.mdx.tsx");
        assert_eq!(specifier("content/blog/a.mdx.tsx", "content/mdx-components.tsx"), "../mdx-components.tsx");
    }

    #[test]
    fn a_line_is_without_its_end() {
        assert_eq!(line_of("one\ntwo\n", 2), (4, 7));
        assert_eq!(line_of("one\ntwo", 2), (4, 7));
        assert_eq!(line_of("one", 9), (3, 3));
    }
}
