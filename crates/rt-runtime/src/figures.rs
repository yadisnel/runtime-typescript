//! The figures of the engine of a core for the metrics of the program (053 FR-003).

use rt_abi::figures::{Engine, set_source};
use rt_engine::engine::core::metrics::impl_fns::get_values;

/// Gives native code the figures, before the cores start.
pub(crate) fn install() {
    set_source(current);
}

fn current() -> Engine {
    let core = crate::core_id().0;
    let mut engine =
        Engine { core, blocking: if core == 0 { crate::blocking::waiting() } else { 0 }, ..Engine::default() };
    let values = get_values();
    let Some(copy) = values.get_local() else { return engine };
    let Some(metadata) = copy.metadata.as_ref() else { return engine };
    for (family, values) in metadata.iter().zip(&copy.values) {
        let Some(value) = values.front() else { continue };
        match family.mf.name.as_str() {
            "rt_core_pinned" => engine.is_pinned = value.d() > 0.0,
            "reactor_tasks_processed" => engine.tasks = value.ui().unwrap_or(0),
            "stall_detector_reported" => engine.stalls = value.ui().unwrap_or(0),
            _ => {}
        }
    }
    engine
}
