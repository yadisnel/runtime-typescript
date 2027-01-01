//! The results that the cache of the project keeps (`data-model.md`): the key has everything that the
//! functions of a request depend on but the files, which each entry lists with their hashes.

use rt_abi::ABI_VERSION;
use rtc_cache::{Found, Inputs, Key, Kind, Store};

use crate::wire::Request;
use crate::worker::Results;
use crate::world::is_same;

/// The key of what `request` gives with the toolchain `toolchain`.
#[must_use]
pub fn key(request: &Request, toolchain: &str) -> Key {
    // The place of the project changes no result.
    let mut asked = request.clone();
    asked.world.root.clear();
    Inputs { toolchain, abi: ABI_VERSION, module: &asked.encode(), ..Inputs::default() }.key("comptime")
}

/// The results of `request` in the cache, when the files that its functions read have not changed.
#[must_use]
pub fn find(store: &Store, key: &Key, request: &Request) -> Option<Results> {
    // A damaged entry is written again.
    let Found::Entry(bytes) = store.get(Kind::Comptime, key) else { return None };
    let results = Results::decode(&bytes).filter(|results| request.is_answered_by(results))?;
    results.reads.iter().all(|read| is_same(&request.world, read)).then_some(results)
}

/// Keeps `results`. Without the entry the next build runs the functions again.
pub fn keep(store: &Store, key: &Key, results: &Results) {
    // The objects have the same problem, and the build says so.
    let _ = store.put(Kind::Comptime, key, &results.encode());
}
