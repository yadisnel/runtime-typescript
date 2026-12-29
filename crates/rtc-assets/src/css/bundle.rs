//! A sheet with those that it imports in their place (045 FR-004), so that a page asks for one file, and with its
//! addresses changed for those that the program serves.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::css::parser::{Body, Item, Problem, Rule, Sheet, parse};
use crate::css::tokens::{Kind, Token};
use crate::css::urls::{Address, address, addressed, is_remote, remote_imports};

/// What is wrong in a sheet or in one that it imports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// The sheet, by its path in the project.
    pub file: String,
    /// What kind of problem it is.
    pub fault: Fault,
    /// What is wrong, and where.
    pub problem: Problem,
}

/// The kinds of problems of a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is not CSS (`asset::css`).
    Css,
    /// It imports a sheet of another site (`asset::remote-import`).
    Remote,
    /// It names a file that is not there (`module::not-found`).
    Missing,
}

/// The text of a sheet and of those it imports, by their paths.
pub type Texts = BTreeMap<String, String>;

/// Reads the sheet `root` and those it imports. `read` gives the bytes of a file of the project.
///
/// # Errors
///
/// Every problem of the sheets.
pub fn texts(root: &str, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Texts, Vec<Wrong>> {
    let mut texts = Texts::new();
    let mut found = Vec::new();
    let mut next = vec![root.to_owned()];
    while let Some(file) = next.pop() {
        if texts.contains_key(&file) {
            continue;
        }
        let bytes = read(&file).unwrap_or_default();
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let mut wrong = |fault, problem| found.push(Wrong { file: file.clone(), fault, problem });
        match std::str::from_utf8(bytes) {
            Err(error) => {
                let start = error.valid_up_to();
                wrong(Fault::Css, Problem { message: "The sheet is not in UTF-8".to_owned(), start, end: start });
            }
            Ok(text) => match parse(text) {
                Err(problems) => {
                    for problem in problems {
                        wrong(Fault::Css, problem);
                    }
                }
                Ok(sheet) => {
                    for problem in remote_imports(&sheet) {
                        wrong(Fault::Remote, problem);
                    }
                    for item in &sheet.items {
                        let Item::Rule(rule) = item else { continue };
                        let Some((place, path)) = import_of(rule) else { continue };
                        let token = &rule.prelude[place];
                        match from(&file, &path) {
                            Some(whole) if read(&whole).is_some() => next.push(whole),
                            whole => {
                                let end = token.start + token.text.len();
                                wrong(Fault::Missing, missing(whole.as_deref(), &path, token.start, end));
                            }
                        }
                    }
                }
            },
        }
        let text = String::from_utf8_lossy(bytes).into_owned();
        texts.insert(file, text);
    }
    found.sort_by(|a, b| (&a.file, a.problem.start).cmp(&(&b.file, b.problem.start)));
    if found.is_empty() { Ok(texts) } else { Err(found) }
}

/// The sheet `root` of `texts` with the ones it imports in the place of each `@import`. `served` gives the address of a file
/// of the project, or nothing when there is none.
///
/// # Errors
///
/// The addresses of files that are not there, and the `@import` after other rules, which a browser would leave out.
pub fn bundled<'t>(
    root: &str,
    texts: &'t Texts,
    served: &dyn Fn(&str) -> Option<String>,
) -> Result<Sheet<'t>, Vec<Wrong>> {
    let bundle = Bundle { texts, served, found: RefCell::default() };
    let sheet = bundle.sheet(root, &mut Vec::new());
    let found = bundle.found.into_inner();
    if found.is_empty() { Ok(sheet) } else { Err(found) }
}

struct Bundle<'t, 's> {
    texts: &'t Texts,
    served: &'s dyn Fn(&str) -> Option<String>,
    found: RefCell<Vec<Wrong>>,
}

impl<'t> Bundle<'t, '_> {
    /// The sheet `file`, which those of `open` import.
    fn sheet(&self, file: &str, open: &mut Vec<String>) -> Sheet<'t> {
        let sheet = self.texts.get(file).and_then(|text| parse(text).ok()).unwrap_or_default();
        open.push(file.to_owned());
        let mut items = Vec::new();
        let mut may_import = true;
        for item in sheet.items {
            let Item::Rule(rule) = item else { continue };
            if !rule.is_at("import") {
                may_import &= rule.is_at("charset") || (rule.is_at("layer") && rule.body.is_none());
                items.extend(self.addressed(file, rule));
                continue;
            }
            let at = rule.at.as_ref().map_or(0, |at| at.start);
            if !may_import {
                let message = "An `@import` goes before the other rules".to_owned();
                self.wrong(file, Fault::Css, Problem { message, start: at, end: at + "@import".len() });
            }
            let Some((place, path)) = import_of(&rule).and_then(|(place, path)| Some((place, from(file, &path)?)))
            else {
                continue;
            };
            // Two sheets that import each other have the rules of each one once, as in a browser.
            if !open.contains(&path) {
                let inner = self.sheet(&path, open);
                items.extend(wrapped(inner.items, rule.prelude, place));
            }
        }
        open.pop();
        Sheet { items }
    }

    /// The rule `rule` of the sheet `file` with the addresses that the program serves.
    fn addressed(&self, file: &str, rule: Rule<'t>) -> Body<'t> {
        let mut served = |address: &Address| {
            let end = address.path.find(['?', '#']).unwrap_or(address.path.len());
            let (path, after) = address.path.split_at(end);
            // `/name` is an address of the program.
            if path.starts_with('/') {
                return None;
            }
            let whole = from(file, path);
            let found = whole.as_deref().and_then(self.served);
            if found.is_none() {
                self.wrong(file, Fault::Missing, missing(whole.as_deref(), path, address.start, address.end));
            }
            found.map(|found| found + after)
        };
        addressed(Sheet { items: vec![Item::Rule(rule)] }, &mut served).items
    }

    fn wrong(&self, file: &str, fault: Fault, problem: Problem) {
        self.found.borrow_mut().push(Wrong { file: file.to_owned(), fault, problem });
    }
}

/// The place of the address in the prelude of an `@import` of a sheet of the project, and the address.
fn import_of(rule: &Rule<'_>) -> Option<(usize, String)> {
    if !rule.is_at("import") {
        return None;
    }
    let (place, path) = rule.prelude.iter().enumerate().find_map(|(place, token)| Some((place, address(token)?)))?;
    (!is_remote(&path)).then_some((place, path))
}

/// The path that `address`, in the file `file`, leads to; nothing out of the project.
fn from(file: &str, address: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in address.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The problem of an `address` that leads to `path`, where there is no file, or out of the project.
fn missing(path: Option<&str>, address: &str, start: usize, end: usize) -> Problem {
    let message = match path {
        Some(path) => format!("There is no file `{path}`"),
        None => format!("`{address}` leads out of the project"),
    };
    Problem { message, start, end }
}

/// The rules `items` of a sheet inside what its `@import` asks for, which comes after the address at `place`: a layer,
/// a condition of what the browser supports and one of the screen.
fn wrapped<'t>(items: Body<'t>, mut prelude: Vec<Token<'t>>, place: usize) -> Body<'t> {
    let mut rest = prelude.split_off(place + 1);
    let mut around: Vec<(&'static str, Vec<Token<'t>>)> = Vec::new();
    skip_spaces(&mut rest);
    if rest.first().is_some_and(|token| token.kind == Kind::Ident && token.text.eq_ignore_ascii_case("layer")) {
        rest.remove(0);
        around.push(("@layer", Vec::new()));
    } else if let Some(name) = taken(&mut rest, "layer(") {
        around.push(("@layer", name));
    }
    skip_spaces(&mut rest);
    if let Some(asked) = taken(&mut rest, "supports(") {
        let bracket = |kind, text| Token { kind, text: Cow::Borrowed(text), start: 0 };
        let open = std::iter::once(bracket(Kind::OpenRound, "("));
        around.push(("@supports", open.chain(asked).chain([bracket(Kind::CloseRound, ")")]).collect()));
    }
    skip_spaces(&mut rest);
    if !rest.is_empty() {
        around.push(("@media", rest));
    }
    around.into_iter().fold(items, |body, (at, prelude)| {
        let at = Some(Token { kind: Kind::At, text: Cow::Borrowed(at), start: 0 });
        vec![Item::Rule(Rule { at, prelude, body: Some(body) })]
    })
}

fn skip_spaces(tokens: &mut Vec<Token<'_>>) {
    let spaces = tokens.iter().take_while(|token| token.kind == Kind::Space).count();
    tokens.drain(..spaces);
}

/// Takes the call of `function`, with its `(`, from the start of `tokens`, and gives what is between its brackets.
fn taken<'t>(tokens: &mut Vec<Token<'t>>, function: &str) -> Option<Vec<Token<'t>>> {
    tokens.first().filter(|token| token.kind == Kind::Function && token.text.eq_ignore_ascii_case(function))?;
    let mut open = 0_usize;
    let end = tokens.iter().position(|token| {
        match token.kind {
            Kind::Function | Kind::OpenRound => open += 1,
            Kind::CloseRound => open -= 1,
            _ => {}
        }
        open == 0
    })?;
    let mut call: Vec<Token<'t>> = tokens.drain(..=end).collect();
    call.pop();
    call.remove(0);
    Some(call)
}
