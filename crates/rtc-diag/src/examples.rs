//! The examples of a page (016 FR-004): the fenced blocks marked `wrong` and `right`, each a small project. A line
//! `// src/a.ts` starts a file, as `// native/a.d.ts` does; an example without one is `src/main.ts`.

/// An example.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example {
    /// Whether it shows the error, or how to write it instead.
    pub wrong: bool,
    /// Its files, as a path and a text.
    pub files: Vec<(String, String)>,
}

/// The examples of a page's text, in order.
#[must_use]
pub fn examples(text: &str) -> Vec<Example> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((_, mark)) = line.strip_prefix("```").and_then(|info| info.split_once(' ')) else { continue };
        let code: Vec<&str> = lines.by_ref().take_while(|line| *line != "```").collect();
        out.push(Example { wrong: mark == "wrong", files: files(&code) });
    }
    out
}

/// The folders of a project whose files an example may have.
const FOLDERS: [&str; 5] = ["src/", "assets/", "native/", "scripts/", "tests/"];

/// The files of an example.
#[must_use]
pub fn files(code: &[&str]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in code {
        if let Some(path) = line.strip_prefix("// ").filter(|path| is_path(path)) {
            out.push((path.to_owned(), String::new()));
            continue;
        }
        if out.is_empty() {
            out.push(("src/main.ts".to_owned(), String::new()));
        }
        if let Some((_, text)) = out.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    out
}

fn is_path(text: &str) -> bool {
    FOLDERS.iter().any(|folder| text.starts_with(folder)) && !text.contains(' ')
}
