//! The marks of the layouts and of the pages in their slots (067 `contracts/api-router.md`): what the browser names the parts
//! of the page that it has on the screen by.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::graph::Graph;

/// How many bytes of the hash a mark has.
const LENGTH: usize = 6;

/// The mark of the file `module`: a hash of it and of every module that it needs. Another version of `rt` gives another one,
/// for the browser asks for the parts as the version of its page does.
pub(crate) fn mark(graph: &Graph, module: usize) -> String {
    let mut known = vec![false; graph.modules.len()];
    known[module] = true;
    let mut next = vec![module];
    let mut found = BTreeMap::new();
    while let Some(id) = next.pop() {
        let own = &graph.modules[id];
        found.insert(own.path.as_str(), rt_blake3::hash(&own.source));
        for target in own.imports.iter().filter_map(|edge| edge.target) {
            if !std::mem::replace(&mut known[target], true) {
                next.push(target);
            }
        }
    }
    let mut hasher = rt_blake3::Hasher::new();
    hasher.update(env!("CARGO_PKG_VERSION").as_bytes());
    hasher.update(graph.modules[module].path.as_bytes());
    for (path, hash) in found {
        hasher.update(&(path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update(&hash);
    }
    let mut out = [0; 32];
    hasher.finalize(&mut out);
    out[..LENGTH].iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}
