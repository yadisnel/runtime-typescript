//! The style sheets of the page of a route: the rules that what its modules write can match go in the page,
//! and the sheets are loaded after what it draws. Under `rt dev` the page waits for its sheets. The client may hear
//! of the sheets, the fonts and the modules of the islands before the page.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use rtc_assets::css::{Sheet, Used, class_names, critical, parse, print};
use rtc_assets::module::quoted;
use rtc_client::islands::{has_island, loads_with_page};
use rtc_resolve::graph::Graph;
use rtc_syntax::imports::ImportKind;

use super::written::Written;
use super::{Assets, SheetFile};
use crate::early;

/// The sheets of a program, for the pages of its routes.
pub(crate) struct Styles<'s> {
    graph: &'s Graph,
    files: &'s BTreeMap<usize, SheetFile>,
    /// Where each font is served.
    fonts: &'s BTreeMap<usize, String>,
    /// The rules of each sheet and the names of its classes.
    sheets: BTreeMap<usize, (Sheet<'s>, BTreeSet<String>)>,
    /// The modules with islands, and whether any of them loads its code with the page.
    islands: BTreeMap<usize, bool>,
    /// Whether a page waits for its sheets.
    is_whole: bool,
    /// What each module writes, once it is known.
    written: RefCell<HashMap<usize, Rc<Written>>>,
}

impl<'s> Styles<'s> {
    /// Those of `graph`, whose files are `assets`.
    pub fn new(graph: &'s Graph, assets: &'s Assets, is_whole: bool) -> Self {
        let Assets { sheets: files, fonts, .. } = assets;
        let parsed = files.iter().filter(|_| !is_whole).filter_map(|(id, file)| {
            let sheet = parse(&file.text).ok()?;
            let names = class_names(&sheet);
            Some((*id, (sheet, names)))
        });
        let own = graph.modules.iter().enumerate().filter_map(|(id, module)| Some((id, module.program.as_ref()?)));
        let islands = own.filter(|(_, module)| has_island(module)).map(|(id, module)| (id, loads_with_page(module)));
        let (sheets, islands) = (parsed.collect(), islands.collect());
        Self { graph, files, fonts, sheets, islands, is_whole, written: RefCell::default() }
    }

    /// The sheets, the fonts and the islands of a page of the modules `roots`, as the router writes them; none when it has
    /// none.
    pub fn of(&self, roots: &[usize]) -> Option<String> {
        if self.files.is_empty() && self.fonts.is_empty() && self.islands.is_empty() {
            return None;
        }
        let mut modules = Vec::new();
        let mut seen = HashSet::new();
        for root in roots {
            self.reach(*root, &mut seen, &mut modules);
        }
        let sheets: Vec<usize> = modules.iter().copied().filter(|id| self.files.contains_key(id)).collect();
        let of_sheets = sheets.iter().map(|id| hint(&self.files[id].address, "style"));
        let fonts = modules.iter().filter_map(|id| self.fonts.get(id));
        // A browser asks for a font without the cookies, also from the same site.
        let hints = of_sheets.chain(fonts.map(|address| hint(address, "font; crossorigin")));
        let of_islands = early::mark(&self.islands_of(roots));
        let hints = hints.map(|hint| quoted(&hint)).chain(of_islands).collect::<Vec<_>>().join(", ");
        if hints.is_empty() {
            return None;
        }
        let links: String = sheets.iter().map(|id| link(&self.files[id].address)).collect();
        let written: Vec<Rc<Written>> = if self.is_whole || sheets.is_empty() {
            Vec::new()
        } else {
            modules.iter().map(|id| self.written(*id)).collect()
        };
        // Nobody knows what a text that is not in the program has.
        if self.is_whole || written.iter().any(|one| one.has_html) {
            return Some(format!("{{ hints: [{hints}], css: [], head: {}, end: \"\" }}", quoted(&links)));
        }
        let css: Vec<String> = self.needed(&sheets, &written).iter().map(|rules| quoted(rules)).collect();
        Some(format!("{{ hints: [{hints}], css: [{}], head: \"\", end: {} }}", css.join(", "), quoted(&links)))
    }

    /// Adds to `modules` the module `id` after those that it imports, which is the order in which they run.
    fn reach(&self, id: usize, seen: &mut HashSet<usize>, modules: &mut Vec<usize>) {
        if !seen.insert(id) {
            return;
        }
        for target in self.imported(id) {
            self.reach(target, seen, modules);
        }
        modules.push(id);
    }

    /// The modules that `id` imports for more than their types.
    fn imported(&self, id: usize) -> impl Iterator<Item = usize> {
        let edges = self.graph.modules[id].imports.iter();
        edges.filter(|edge| edge.kind == ImportKind::Value).filter_map(|edge| edge.target)
    }

    /// The modules with the islands that load with a page of the modules `roots`. What an island imports is a part of it, so
    /// the islands there have no module of their own in the page.
    fn islands_of(&self, roots: &[usize]) -> Vec<usize> {
        let mut found = Vec::new();
        if self.islands.is_empty() {
            return found;
        }
        let mut seen: HashSet<usize> = roots.iter().copied().collect();
        let mut waiting: VecDeque<usize> = roots.iter().copied().collect();
        while let Some(id) = waiting.pop_front() {
            let island = self.islands.get(&id);
            found.extend(island.filter(|loads| **loads).map(|_| id));
            if island.is_none() || roots.contains(&id) {
                waiting.extend(self.imported(id).filter(|target| seen.insert(*target)));
            }
        }
        found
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

/// What a client is told of a file before the page: the value of a `Link`, where `kind` is what it is for.
fn hint(address: &str, kind: &str) -> String {
    format!("<{address}>; rel=preload; as={kind}")
}

fn link(address: &str) -> String {
    let address = address.replace('&', "&amp;").replace('"', "&quot;");
    format!("<link rel=\"stylesheet\" href=\"{address}\">")
}
