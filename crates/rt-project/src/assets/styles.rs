//! The style sheets of the page of a route (045 FR-005): the rules that what its modules write can match go in the page,
//! and the sheets are loaded after what it draws. Under `rt dev` the page waits for its sheets.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use rtc_assets::css::{Sheet, Used, class_names, critical, parse, print};
use rtc_assets::module::quoted;
use rtc_resolve::graph::Graph;
use rtc_syntax::imports::ImportKind;

use super::SheetFile;
use super::written::Written;

/// The sheets of a program, for the pages of its routes.
pub(crate) struct Styles<'s> {
    graph: &'s Graph,
    files: &'s BTreeMap<usize, SheetFile>,
    /// The rules of each sheet and the names of its classes.
    sheets: BTreeMap<usize, (Sheet<'s>, BTreeSet<String>)>,
    /// Whether a page waits for its sheets.
    is_whole: bool,
    /// What each module writes, once it is known.
    written: RefCell<HashMap<usize, Rc<Written>>>,
}

impl<'s> Styles<'s> {
    /// Those of `graph`, whose sheets are `files`.
    pub fn new(graph: &'s Graph, files: &'s BTreeMap<usize, SheetFile>, is_whole: bool) -> Self {
        let parsed = files.iter().filter(|_| !is_whole).filter_map(|(id, file)| {
            let sheet = parse(&file.text).ok()?;
            let names = class_names(&sheet);
            Some((*id, (sheet, names)))
        });
        Self { graph, files, sheets: parsed.collect(), is_whole, written: RefCell::default() }
    }

    /// The sheets of a page of the modules `roots`, as the router writes them; none when it has none.
    pub fn of(&self, roots: &[usize]) -> Option<String> {
        if self.files.is_empty() {
            return None;
        }
        let mut modules = Vec::new();
        let mut seen = HashSet::new();
        for root in roots {
            self.reach(*root, &mut seen, &mut modules);
        }
        let sheets: Vec<usize> = modules.iter().copied().filter(|id| self.files.contains_key(id)).collect();
        if sheets.is_empty() {
            return None;
        }
        let links: String = sheets.iter().map(|id| link(&self.files[id].address)).collect();
        let written: Vec<Rc<Written>> =
            if self.is_whole { Vec::new() } else { modules.iter().map(|id| self.written(*id)).collect() };
        // Nobody knows what a text that is not in the program has.
        if self.is_whole || written.iter().any(|one| one.has_html) {
            return Some(format!("{{ css: [], head: {}, end: \"\" }}", quoted(&links)));
        }
        let css: Vec<String> = self.needed(&sheets, &written).iter().map(|rules| quoted(rules)).collect();
        Some(format!("{{ css: [{}], head: \"\", end: {} }}", css.join(", "), quoted(&links)))
    }

    /// Adds to `modules` the module `id` after those that it imports, which is the order in which they run.
    fn reach(&self, id: usize, seen: &mut HashSet<usize>, modules: &mut Vec<usize>) {
        if !seen.insert(id) {
            return;
        }
        for edge in self.graph.modules[id].imports.iter().filter(|edge| edge.kind == ImportKind::Value) {
            if let Some(target) = edge.target {
                self.reach(target, seen, modules);
            }
        }
        modules.push(id);
    }

    fn written(&self, id: usize) -> Rc<Written> {
        let known = self.written.borrow().get(&id).cloned();
        known.unwrap_or_else(|| {
            let own = Rc::new(Written::of(&self.graph.modules[id], self.files));
            self.written.borrow_mut().insert(id, Rc::clone(&own));
            own
        })
    }

    /// The rules of each one of `sheets` that the page may need, without the sheets that have none.
    fn needed(&self, sheets: &[usize], written: &[Rc<Written>]) -> Vec<String> {
        let mut used = Used::default();
        for one in written {
            used.elements.extend(one.elements.iter().cloned());
            used.classes.extend(one.classes.iter().cloned());
        }
        let own = sheets.iter().filter_map(|id| self.sheets.get(id));
        for name in own.clone().flat_map(|(_, names)| names) {
            if written.iter().any(|one| one.may_have(name)) {
                used.classes.insert(name.clone());
            }
        }
        // `</style>` ends a style wherever it is, and in a sheet it can only be in a text.
        let rules = own.map(|(sheet, _)| print(&critical(sheet, &used)).replace("</", "<\\/"));
        rules.filter(|rules| !rules.is_empty()).collect()
    }
}

fn link(address: &str) -> String {
    let address = address.replace('&', "&amp;").replace('"', "&quot;");
    format!("<link rel=\"stylesheet\" href=\"{address}\">")
}
