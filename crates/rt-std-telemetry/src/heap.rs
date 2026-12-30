//! What the heaps of the cores hold, in JSON (FR-013).

use rt_gc::census::Census;
use rt_json_core::go::write_string;

use crate::otlp::{list, put};

/// The heap of a core.
#[derive(Clone, Debug)]
pub struct CoreHeap {
    /// The core.
    pub core: u32,
    /// The bytes that its heap may take.
    pub limit: usize,
    /// Its live objects.
    pub census: Census,
}

/// The body of the answer; `name` gives the name of a type, when it has one.
#[must_use]
pub fn json(cores: &[CoreHeap], name: impl Fn(u32) -> Option<String>) -> Vec<u8> {
    let kind = |out: &mut String, type_id: u32| {
        put(out, format_args!("{{\"id\":{type_id},\"name\":"));
        match name(type_id) {
            Some(name) => write_string(&name, out),
            None => out.push_str("null"),
        }
    };
    let mut out = "{\"cores\":".to_owned();
    list(&mut out, cores, |out, CoreHeap { core, limit, census }| {
        let objects: u64 = census.types.iter().map(|count| count.objects).sum();
        let bytes: u64 = census.types.iter().map(|count| count.bytes).sum();
        put(out, format_args!("{{\"core\":{core},\"limit\":{limit},\"objects\":{objects},\"bytes\":{bytes}"));
        out.push_str(",\"types\":");
        list(out, &census.types, |out, count| {
            kind(out, count.type_id);
            put(out, format_args!(",\"objects\":{},\"bytes\":{}}}", count.objects, count.bytes));
        });
        out.push_str(",\"retainers\":");
        match &census.retainers {
            Some(retainers) => list(out, retainers, |out, retainer| {
                kind(out, retainer.type_id);
                put(out, format_args!(",\"bytes\":{},\"retained\":{}}}", retainer.bytes, retainer.retained));
            }),
            None => out.push_str("null"),
        }
        out.push('}');
    });
    out.push('}');
    out.into_bytes()
}
