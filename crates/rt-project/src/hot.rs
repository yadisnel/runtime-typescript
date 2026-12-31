//! What `rt dev` changes in the pages while they are open: where the code of each island is, and the files whose code
//! only the islands have.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

use rtc_client::islands::{Island, has_only_islands};
use rtc_client::{Live, shape};
use rtc_resolve::graph::Graph;
use rtc_resolve::rules::{Context, Root, root_folder};
use rtc_syntax::imports::ImportKind;
use rtc_types::Checked;
use rtc_types::intern::Interner;

/// Where the browser finds an island.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// The address of its module and its name there, as its element in a page has them.
    pub address: String,
    /// What the server writes in the page besides its elements: the form of its props and the files with its texts. The new
    /// code of an island reads that of the page only when it is the same.
    pub given: String,
}

/// The islands of a build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Islands {
    /// The address of the module with the runtime.
    pub runtime: String,
    /// The place of each one, by its module and its export.
    pub places: BTreeMap<(String, String), Place>,
    /// The files whose code no page has but in its islands.
    pub files: BTreeSet<PathBuf>,
}

/// What the props of `island` are, for [`Place::given`].
pub(crate) fn props(checked: &Checked, types: &mut Interner, island: &Island) -> String {
    island.props.and_then(|props| shape(&checked.program, types, props)).unwrap_or_default()
}

/// The files of [`Islands::files`]: those that run in the browser and that nothing of the server reaches except through a
/// module that has only islands. `ids` has the place in the graph of each file of the program.
pub(crate) fn files(
    checked: &Checked,
    live: &Live,
    (graph, ids): (&Graph, &[usize]),
    context: &Context,
) -> BTreeSet<PathBuf> {
    let program = &checked.program;
    let of_islands: BTreeSet<usize> = live
        .files
        .iter()
        .filter(|file| program.module(**file).is_some_and(|module| has_only_islands(&module.ast)))
        .filter_map(|file| ids.get(*file).copied())
        .filter(|id| !graph.entries.contains(id))
        .collect();
    let mut reached: BTreeSet<usize> = graph.entries.iter().copied().collect();
    let mut pending: VecDeque<usize> = graph.entries.iter().copied().collect();
    while let Some(id) = pending.pop_front() {
        let edges = graph.modules[id].imports.iter().filter(|edge| edge.kind == ImportKind::Value);
        for target in edges.filter_map(|edge| edge.target) {
            if !of_islands.contains(&target) && reached.insert(target) {
                pending.push_back(target);
            }
        }
    }
    let of_browser = live.files.iter().filter_map(|file| ids.get(*file).copied()).filter(|id| !reached.contains(id));
    let path = |id: usize| {
        let module = &graph.modules[id];
        let folder = root_folder(context, &module.root).ok().filter(|_| module.root != Root::Std)?;
        Some(PathBuf::from(folder).join(&module.path))
    };
    of_browser.filter_map(path).collect()
}
