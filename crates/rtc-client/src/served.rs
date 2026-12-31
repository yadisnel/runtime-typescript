//! The names that the modules of the browser are served by. The name of each one says what its text is, and a text has the
//! names of the modules that it imports and loads, which may load it too: until all have theirs, a text has marks.

use std::collections::BTreeSet;

use crate::{Code, Mapping};

/// Gives the name that the file `<name>.js` with these bytes is served by.
type Serve<'s> = dyn Fn(&str, &[u8]) -> String + 's;

/// What is written of a module.
pub(crate) struct Written {
    pub text: String,
    pub mappings: Vec<Mapping>,
    /// The modules that it imports.
    pub imports: Vec<usize>,
    /// Those that it loads.
    pub loads: Vec<usize>,
}

pub(crate) struct Names<'s> {
    serve: &'s Serve<'s>,
    /// The name of each module without the part that its text gives.
    own: Vec<String>,
    /// What the texts have in place of the names: each is as long as the name, so nothing else of a text moves.
    marks: Vec<String>,
}

impl<'s> Names<'s> {
    /// Those of `modules`, each with its short name and its path in the program.
    pub fn new(modules: impl Iterator<Item = (String, String)>, serve: &'s Serve<'s>) -> Self {
        let mark = |(own, path): (String, String)| (serve(&own, format!("{own} of {path}").as_bytes()), own);
        let (marks, own) = modules.map(mark).unzip();
        Self { serve, own, marks }
    }

    pub fn marks(&self) -> &[String] {
        &self.marks
    }

    /// The modules `written` with their names.
    pub fn give(&self, written: &[Written]) -> Vec<Code> {
        let reached: Vec<BTreeSet<usize>> = (0..written.len()).map(|at| reached(written, at)).collect();
        let mut names: Vec<Option<String>> = vec![None; written.len()];
        let next = |names: &[Option<String>]| {
            let is_ready = |at: usize| reached[at].iter().all(|to| names[*to].is_some() || reached[*to].contains(&at));
            (0..names.len()).find(|at| names[*at].is_none() && is_ready(*at))
        };
        while let Some(at) = next(&names) {
            // The names of a circle change when any of its texts does.
            let circle = reached[at].iter().copied().filter(|to| *to != at && reached[*to].contains(&at));
            let texts: String = [at].into_iter().chain(circle).map(|one| self.text(&written[one], &names)).collect();
            names[at] = Some((self.serve)(&self.own[at], texts.as_bytes()));
        }
        let name = |at: usize| names[at].clone().unwrap_or_default();
        let code = |(at, one): (usize, &Written)| Code {
            name: name(at),
            text: self.text(one, &names),
            imports: one.imports.iter().map(|to| name(*to)).collect(),
            mappings: one.mappings.clone(),
        };
        written.iter().enumerate().map(code).collect()
    }

    /// The text of `one` with the `names` that are known.
    fn text(&self, one: &Written, names: &[Option<String>]) -> String {
        let to = one.imports.iter().chain(&one.loads);
        let known = to.filter_map(|to| Some((&self.marks[*to], names[*to].as_ref()?)));
        known.fold(one.text.clone(), |text, (mark, name)| text.replace(mark, name))
    }
}

/// The modules that the module `at` leads to.
fn reached(written: &[Written], at: usize) -> BTreeSet<usize> {
    let next = |at: usize| written[at].imports.iter().chain(&written[at].loads).copied();
    let mut found = BTreeSet::new();
    let mut pending: Vec<usize> = next(at).collect();
    while let Some(to) = pending.pop() {
        if found.insert(to) {
            pending.extend(next(to));
        }
    }
    found
}
