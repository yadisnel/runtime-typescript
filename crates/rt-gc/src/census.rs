//! What the heap of a core holds, by type, and the objects that keep the most alive (053 FR-013).

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ptr::NonNull;

use crate::collect::Collector;
use crate::dominators::{Graph, retained};
use crate::mark::{Slot, each_slot};
use crate::object::{header, is_object};

/// The bytes that the search of the retainers takes for each object and for each pointer.
const OBJECT_ROOM: usize = 72;
const POINTER_ROOM: usize = 12;

/// The live objects of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeCount {
    /// The type.
    pub type_id: u32,
    /// How many there are.
    pub objects: u64,
    /// The bytes of their cells.
    pub bytes: u64,
}

/// An object, and what would die with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retainer {
    /// Its type.
    pub type_id: u32,
    /// The bytes of its cell.
    pub bytes: u64,
    /// Those of all that only it keeps alive, its own included.
    pub retained: u64,
}

/// The live objects of a heap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Census {
    /// The types with objects, the one with the most bytes first.
    pub types: Vec<TypeCount>,
    /// The objects that keep the most alive, the largest first. None when the core has no memory left to find them.
    pub retainers: Option<Vec<Retainer>>,
}

/// An object of the heap.
#[derive(Clone, Copy)]
struct Object {
    start: NonNull<u8>,
    type_id: u32,
    bytes: u32,
}

/// The number of the object at `address` among those of the heap, which are in the order of their addresses.
fn find(objects: &[Object], address: usize) -> Option<u32> {
    objects
        .binary_search_by_key(&address, |object| object.start.addr().get())
        .ok()
        .and_then(|at| u32::try_from(at).ok())
}

/// Calls `f` with the address of each object of the heap that `object`, whose cell has `bytes`, holds.
fn each_held(collector: &Collector, object: NonNull<u8>, bytes: usize, f: &mut dyn FnMut(usize)) {
    let mut look = |_, slot| {
        let target = match slot {
            Slot::Precise(value) => Some(value.addr()).filter(|address| is_object(*address)),
            Slot::Ambiguous(value) => collector.space.find(value.addr()).map(|object| object.addr().get()),
        };
        if let Some(target) = target {
            f(target);
        }
    };
    // SAFETY: an object of a heap that was just swept, whose cell was initialized whole.
    unsafe { each_slot(&collector.types, object, header(object), (0, bytes), &mut look) };
}

/// Counts the objects of a heap without dead ones; `roots` are those that something outside of the heap holds.
pub(crate) fn take(collector: &Collector, roots: &[NonNull<u8>], most: usize, room: usize) -> Census {
    let mut counts: BTreeMap<u32, TypeCount> = BTreeMap::new();
    let (mut objects, mut pointers) = (0_usize, 0_usize);
    for run in collector.space.runs() {
        run.each_object(|object, header| {
            let type_id = header.type_id();
            let count = counts.entry(type_id).or_insert(TypeCount { type_id, objects: 0, bytes: 0 });
            count.objects += 1;
            count.bytes += run.cell as u64;
            objects += 1;
            each_held(collector, object, run.cell, &mut |_| pointers += 1);
        });
    }
    let mut types: Vec<TypeCount> = counts.into_values().collect();
    types.sort_by_key(|count| (Reverse(count.bytes), count.type_id));
    let needed = objects.saturating_mul(OBJECT_ROOM).saturating_add(pointers.saturating_mul(POINTER_ROOM));
    let has_room = needed <= room && u32::try_from(objects.max(pointers)).is_ok_and(|count| count < u32::MAX);
    Census { types, retainers: has_room.then(|| largest(collector, roots, most, objects)) }
}

/// The objects that keep the most alive.
fn largest(collector: &Collector, roots: &[NonNull<u8>], most: usize, count: usize) -> Vec<Retainer> {
    let mut objects: Vec<Object> = Vec::with_capacity(count);
    for run in collector.space.runs() {
        let bytes = u32::try_from(run.cell).unwrap_or(u32::MAX);
        run.each_object(|start, header| objects.push(Object { start, type_id: header.type_id(), bytes }));
    }
    objects.sort_unstable_by_key(|object| object.start);
    let graph = graph(collector, &objects);
    let roots: Vec<u32> = roots.iter().filter_map(|root| find(&objects, root.addr().get())).collect();
    let sizes: Vec<u32> = objects.iter().map(|object| object.bytes).collect();
    let totals = retained(&graph, &roots, &sizes);
    let mut order: Vec<usize> = (0..totals.len()).collect();
    order.sort_unstable_by_key(|at| (Reverse(totals[*at]), *at));
    let retainer =
        |at: usize| Retainer { type_id: objects[at].type_id, bytes: objects[at].bytes.into(), retained: totals[at] };
    order.into_iter().take(most).map(retainer).collect()
}

/// The pointers between the objects, in the order of their numbers.
fn graph(collector: &Collector, objects: &[Object]) -> Graph {
    let mut graph = Graph { ends: Vec::with_capacity(objects.len()), targets: Vec::new() };
    for own in objects {
        // One that is not in the list is of an arena or of read-only memory.
        each_held(collector, own.start, own.bytes as usize, &mut |target| graph.targets.extend(find(objects, target)));
        graph.ends.push(u32::try_from(graph.targets.len()).unwrap_or(u32::MAX));
    }
    graph
}
