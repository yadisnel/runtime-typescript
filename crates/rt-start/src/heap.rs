//! What the server gives of the heaps of the cores (053 FR-013).

use rt_abi::error::ErrorClass;
use rt_gc::Heap;
use rt_gc::object::kind;
use rt_runtime::settings::Settings;
use rt_runtime::{CoreId, core_count, submit_to};
use rt_std_http::fetch_bridge::Later;
use rt_std_telemetry::heap::{CoreHeap, json};

/// How many objects of each core are shown among those that keep the most alive.
const RETAINERS: usize = 20;
/// The types that every program has.
const BUILT_IN: [(u32, &str); 11] = [
    (kind::STRING, "string"),
    (kind::ARRAY, "array"),
    (kind::ELEMENTS, "elements"),
    (kind::BIGINT, "bigint"),
    (kind::CONTINUATION, "continuation"),
    (kind::POINTER, "pointer"),
    (kind::CLOSURE, "closure"),
    (kind::DYNAMIC, "unknown"),
    (kind::SYMBOL, "symbol"),
    (kind::WEAK_CELL, "weak cell"),
    (kind::MATCH, "match"),
];

/// Counts the objects of every core, one core after another.
pub fn heaps(settings: Settings) -> Later<Vec<u8>> {
    Box::pin(async move {
        let mut cores = Vec::new();
        for core in 0..core_count() {
            let take = || (Heap::limit(), Heap::census(RETAINERS));
            let (limit, census) = submit_to(CoreId(core), take).await;
            cores.push(CoreHeap { core, limit, census });
        }
        json(&cores, |id| name(settings, id))
    })
}

fn name(settings: Settings, id: u32) -> Option<String> {
    let built_in = BUILT_IN.iter().find(|(kind, _)| *kind == id).map(|(_, name)| *name);
    let error = || ErrorClass::ALL.into_iter().find(|class| class.type_id() == id).map(ErrorClass::name);
    // The compiler gives the names of the types of a program that asks for them.
    let own = || settings.text(&format!("type.{id}"));
    built_in.or_else(error).or_else(own).map(str::to_owned)
}
